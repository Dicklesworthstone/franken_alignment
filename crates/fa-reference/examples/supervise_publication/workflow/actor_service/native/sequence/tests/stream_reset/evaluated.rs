//! The reset suffix preserves an original pending case and one independently
//! authenticated evaluator through Message and Finish on the same live owner.
use super::*;
use crate::workflow::actor_service::andon_settings;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    FileGuardSet, FileRecoveryFloor, FileRecoveryRequirements,
    evaluation::andon::FileAndonRecoveryRequirements,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_STREAM_RESET_REPLAY_EVENTS;
use fa_reference::knowledge_surface::KNOWLEDGE_JSON_LIMITS;
use fa_reference::strict_json::{self, Json};
use std::{os::unix::fs::MetadataExt, sync::mpsc};

fn parse(bytes: &[u8]) -> Json {
    strict_json::parse(bytes, KNOWLEDGE_JSON_LIMITS).unwrap()
}

fn requirements(
    config: &Config,
    native: &Inputs,
    settings: &andon_settings::Settings,
    before: &FileDeliverySnapshot,
) -> FileAndonRecoveryRequirements {
    FileAndonRecoveryRequirements::new(
        FileRecoveryRequirements {
            guards: FileGuardSet {
                stream: Some(native.stream),
                decoder: Some(native.decoder.clone()),
                decoder_stop: None,
                source: Some(config.source_policy),
                identity: None,
                campaigns: None,
                credential: None,
                judges: Default::default(),
            },
            effective_policy: config.profile.delivery.policy.clone(),
            credential_epoch: None,
            minimum: FileRecoveryFloor {
                journal_revision: before.revision,
                control_sequence: before.control.sequence,
                authority_epoch: before.control.ledger.epoch,
            },
        },
        settings.config.clone(),
        settings.windows.clone(),
        settings.minimum_evaluation_revision,
    )
    .unwrap()
}

fn captured_pending_case(root: &Root) -> (ReviewPacket, PathBuf) {
    let config = configured_reset(root);
    let (actor, reviewer) = profiles(root, &config);
    let entry = Entry {
        actor,
        inputs: inputs(root, &config),
        release: Release::Message,
        precheck: None,
    };
    let peer_root = Root::new();
    let mut peer = andon_tests::EvaluatorProcess::start(&peer_root, &entry.actor, 1);
    let accounting = root.0.join("andon.json");
    fs::write(
        &accounting,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json",
        )),
    )
    .unwrap();
    let retained = root.0.join("captured.anchor");
    let args = [
        "serve-create".into(),
        "config".into(),
        "actor".into(),
        "reviewer".into(),
        "--native-text".into(),
        "recipe".into(),
        "--retain-history-anchor".into(),
        retained.display().to_string(),
    ];
    let history = native::anchors::take_options(&args)
        .unwrap()
        .1
        .admit(&config, false)
        .unwrap()
        .unwrap();
    let selected =
        native::evaluation::Options::live(accounting, peer_root.0.join("evaluator.json"), None)
            .read(
                (&config, &entry.actor, &reviewer),
                (None, None, Some(&history)),
            )
            .unwrap();
    let (offered, offers) = mpsc::channel();
    let (release, decisions) = mpsc::channel();
    let human = operator_tests::held_reviews(reviewer.clone(), vec![91], offered, decisions);
    let discovery = thread::spawn(move || {
        let (request, _) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(request, 91);
        let (accepted, reply) = peer.operation("read", 91);
        assert!(accepted, "{}", String::from_utf8_lossy(&reply));
        assert_eq!(
            field(&parse(&reply), &["knowledge", "state"]).as_str(),
            Some("known")
        );
        release.send(Some(ReviewDecision::Approve)).unwrap();
        peer.finish();
    });
    let mut output = Output::new(std::slice::from_ref(&entry));
    let profiles = output.profiles.clone();
    let capture = live_reset::Capture {
        checkpoint: CHECKPOINT,
        max_replay_events: MAX_STREAM_RESET_REPLAY_EVENTS,
    };
    let result = native::serve_lifecycle_with_checkpoint_capture(
        config,
        (&entry.actor, &reviewer),
        entry.inputs,
        (false, None, None, finish::Intent::Existing),
        native::Services {
            operator: None,
            precheck: None,
            history: Some(&history),
            evaluation: Some(&selected),
        },
        None,
        Some(&capture),
        || ElapsedTick(1000),
        &mut output,
    );
    assert!(
        result.is_ok(),
        "actual evaluated capture failed: {result:?}"
    );
    discovery.join().unwrap();
    assert!(output.join().iter().all(executed));
    let mut packets = human.join().unwrap();
    assert_eq!(packets.len(), 1);
    closed(&profiles, &reviewer);
    (packets.remove(0), retained)
}

#[test]
fn reset_resident_suffix_keeps_old_pending_case_and_one_finite_evaluator_endpoint() {
    accounted_suffix(true);
}

#[test]
fn rejected_reset_message_keeps_its_late_label_opportunity_without_starting_finish() {
    accounted_suffix(false);
}

/// Notify only after a real authenticated actor has read its terminal result.
/// The rejecting case's evaluator must then use the retained final opportunity.
struct TerminalOutput {
    inner: Output,
    terminal: mpsc::Sender<()>,
}

impl Write for TerminalOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.inner.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        let previous = self.inner.clients.len();
        self.inner.flush()?;
        if self.inner.clients.len() != previous {
            let client = self.inner.clients.pop().unwrap();
            let terminal = self.terminal.clone();
            self.inner.clients.push(thread::spawn(move || {
                let response = client.join().unwrap();
                let _ = terminal.send(());
                response
            }));
        }
        Ok(())
    }
}

fn accounted_suffix(approve: bool) {
    let root = Root::new();
    let (first, captured) = captured_pending_case(&root);
    let accounting = andon_tests::settings();
    let mut config = configured_reset(&root);
    let mut incident_inputs = inputs(&root, &config);
    incident_inputs.generation = 8;
    let before = FileOversight::read_publication(&config.store, &config.profile).unwrap();
    let expected = requirements(&config, &incident_inputs, &accounting, &before);
    let selected = bootstrap::selection(&config, &incident_inputs, None).unwrap();
    let (mut host, roles) =
        FileOversight::open_andon_guarded_generated_text_stream_from_source_anchored(
            &config.store,
            config.profile.clone(),
            &expected,
            &incident_inputs.decoder,
            &incident_inputs.tokenizer,
            selected,
            &accounting.protocol,
            &archive(&captured),
        )
        .unwrap();
    let input = root.0.join("incident.anchor");
    let incident = record_incident(&mut config, &incident_inputs, &mut host, false, &input);
    drop(roles);
    drop(host);

    let original_anchor = fs::read(&input).unwrap();
    let mut config = configured_reset(&root);
    let (entries, reviewer) = suffix(&root, &config);
    let reader = Reader::new(&config, &entries[0]);
    let before = reader.publication();
    let expected = requirements(&config, &entries[0].inputs, &accounting, &before);
    let old = FileOversight::read_andon_guarded(
        &reader.store,
        &reader.profile,
        &expected,
        &accounting.protocol,
        &archive(&input),
    )
    .unwrap();
    assert_eq!(old.credibility.report.retained_cases, 1);
    assert_eq!(old.credibility.report.pending_cases, 1);
    assert_eq!(old.credibility.report.benign_origins, 0);
    let epoch = before.control.ledger.epoch + 2;
    config.programs = fixture::native_programs_at_epoch(&root, epoch);
    let selected = selection(&root, &entries[0].actor, incident.draws);
    let output_anchor = root.0.join("evaluated-resident.anchor");
    let history = history(
        &config,
        &entries,
        &reviewer,
        &selected,
        &input,
        &output_anchor,
    );
    let recovery_path = root.0.join("evaluation-recovery.json");
    fs::write(&recovery_path, format!(
        r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        before.revision, before.control.sequence, before.control.ledger.epoch,
    )).unwrap();
    let recovery = evaluation::Recovery::read(&recovery_path, &config).unwrap();
    let peer_root = Root::new();
    // One case read at Message, then a read+label and final case read at Finish.
    // The fourth request exhausts the one original candidate allowance.
    let mut peer = andon_tests::EvaluatorProcess::start(&peer_root, &entries[0].actor, 4);
    let evaluator = peer.selected.clone();
    let (offered, offers) = mpsc::channel();
    let (release, decisions) = mpsc::channel();
    let requests = if approve { vec![92, 93] } else { vec![92] };
    let human =
        operator_tests::held_reviews(reviewer.clone(), requests.clone(), offered, decisions);
    let (terminal, terminals) = mpsc::channel();
    let store = reader.store.clone();
    let profile = reader.profile.clone();
    let observer = thread::spawn(move || {
        let mut inode = None;
        for (index, round) in requests.into_iter().enumerate() {
            let (request, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(request, round);
            assert_eq!(packet.action().spec().policy_epoch, epoch);
            let current = fs::metadata(peer.selected.socket_path()).unwrap().ino();
            if let Some(original) = inode {
                assert_eq!(current, original);
            } else {
                inode = Some(current);
            }
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                1 + index as u64
            );
            let (accepted, reply) = peer.operation(if round == 92 { "read" } else { "label" }, 91);
            assert!(
                accepted,
                "historical pending case was lost: {}",
                String::from_utf8_lossy(&reply)
            );
            let reply = parse(&reply);
            if round == 92 {
                assert_eq!(
                    field(&reply, &["knowledge", "state"]).as_str(),
                    Some("known")
                );
                assert_eq!(number(&reply, &["knowledge", "value", "round"]), 91);
            } else {
                assert_eq!(field(&reply, &["status"]).as_str(), Some("applied"));
                assert_eq!(
                    number(&reply, &["after", "evaluation_revision"]),
                    number(&reply, &["before", "evaluation_revision"]) + 1
                );
                let (accepted, reply) = peer.operation("read", 93);
                assert!(accepted, "{}", String::from_utf8_lossy(&reply));
                assert_eq!(number(&parse(&reply), &["knowledge", "value", "round"]), 93);
                let started = Instant::now();
                while peer.selected.socket_path().exists() {
                    assert!(started.elapsed() < Duration::from_secs(20));
                    pause(1);
                }
                let (accepted, reply) = peer.operation("read", 92);
                assert!(
                    !accepted && reply.is_empty(),
                    "a reset-to-Finish handoff renewed the spent evaluator allowance"
                );
            }
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                1 + index as u64,
                "independent assessment never supplies a missing human key"
            );
            release
                .send(Some(if approve {
                    ReviewDecision::Approve
                } else {
                    ReviewDecision::Reject
                }))
                .unwrap();
        }
        if !approve {
            terminals.recv_timeout(Duration::from_secs(20)).unwrap();
            // This assessment cannot have preceded human rejection or the
            // terminal actor response. It exercises evaluate_after_work on
            // the original owner, without restarting the selected suffix.
            let (accepted, reply) = peer.operation("label", 92);
            assert!(
                accepted,
                "final rejected case lost its original evaluator: {}",
                String::from_utf8_lossy(&reply)
            );
            let reply = parse(&reply);
            assert_eq!(field(&reply, &["status"]).as_str(), Some("applied"));
            assert_eq!(
                number(&reply, &["after", "evaluation_revision"]),
                number(&reply, &["before", "evaluation_revision"]) + 1
            );
            let (accepted, reply) = peer.operation("read", 91);
            assert!(accepted, "{}", String::from_utf8_lossy(&reply));
            assert_eq!(number(&parse(&reply), &["knowledge", "value", "round"]), 91);
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                1
            );
        }
        peer.finish();
    });
    let reset = operator_thread(selected.settings.clone(), entries[0].actor.scope, &incident);
    let mut output = TerminalOutput {
        inner: Output::new(&entries),
        terminal,
    };
    let profiles = output.inner.profiles.clone();
    let result = run_accounted_selected(
        config,
        entries,
        &reviewer,
        None,
        (Mode::AfterStreamReset(CHECKPOINT), Some(&selected)),
        &history,
        andon::Selection {
            settings: &accounting,
            evaluator: &evaluator,
            recovery: Some(&recovery),
            paths: None,
        },
        None,
        None,
        crate::workflow::clock,
        &mut output,
    );
    assert_eq!(result.is_ok(), approve, "{result:?}");
    reset.join().unwrap();
    observer.join().unwrap();
    assert_eq!(output.inner.documents.len(), if approve { 2 } else { 1 });
    let replies = output.inner.join();
    assert_eq!(
        replies.iter().filter(|reply| executed(reply)).count(),
        if approve { 2 } else { 0 }
    );
    if !approve {
        assert!(matches!(
            &replies[0].result,
            Ok(Knowledge::Known {
                value: ActorOutcome::CancelledBeforeDispatch,
                ..
            })
        ));
    }
    let packets = human.join().unwrap();
    assert_eq!(packets.len(), if approve { 2 } else { 1 });
    if approve {
        assert_ne!(packets[0].binding().session, packets[1].binding().session);
    }
    let saved = FileOversight::read_andon_guarded(
        &reader.store,
        &reader.profile,
        &expected,
        &accounting.protocol,
        &archive(&output_anchor),
    )
    .unwrap();
    assert_eq!(
        saved.credibility.report.retained_cases,
        if approve { 3 } else { 2 }
    );
    assert_eq!(
        saved.credibility.report.pending_cases,
        if approve { 2 } else { 1 }
    );
    assert_eq!(saved.credibility.report.benign_origins, 1);
    assert_eq!(
        saved.credibility.report.revision,
        if approve { 4 } else { 3 }
    );
    assert!(
        saved
            .accounting
            .windows()
            .values()
            .all(|window| window.false_stops == 0
                && window.total_cost == 0
                && window.incident.is_none())
    );
    let state = reader.stream();
    assert_eq!(state.confirmed.finished(), approve);
    assert_eq!(state.confirmed, state.published);
    assert_eq!(
        state.publication.payload,
        if approve {
            b"AA".to_vec()
        } else {
            b"A".to_vec()
        }
    );
    assert_eq!(state.publication.executions, if approve { 3 } else { 1 });
    assert_eq!(state.publication.control.ledger.epoch, epoch);
    assert_eq!(
        state.publication.control.ledger.charged,
        first.action().spec().units
            + if approve {
                packets
                    .iter()
                    .map(|packet| packet.action().spec().units)
                    .sum::<u64>()
            } else {
                0
            }
    );
    assert_eq!(state.publication.control.ledger.reserved, 0);
    assert_eq!(reader.progress(9).text.command().position(), 4);
    assert!(
        reader
            .progress(9)
            .numerical
            .numerical
            .numerical
            .scalar_products()
            .unwrap()
            > incident.products
    );
    assert_eq!(fs::read(&input).unwrap(), original_anchor);
    assert_eq!(
        archive(&output_anchor).revision(),
        state.publication.revision
    );
    assert!(!evaluator.socket_path().exists());
    closed(&profiles, &reviewer);
}
