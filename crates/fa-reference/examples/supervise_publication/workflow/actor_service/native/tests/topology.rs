//! Actual original inference, helper processes, actor/human sockets and source
//! checkpoints. Fixture weights/graphs make no deployment or detector claim.
use super::super::topology as mediated;
use super::*;
use crate::workflow::actor_service::learned::anchors as archive;
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
    mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
    reviewer::peer::control::{StopClientProgress, StopControlReceipt},
};
use fa_reference::action::consequence::mediation::MAX_CHECK_EDGE_VISITS;
use std::{fs, io::Cursor, path::PathBuf};

const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn graph(generation: u64) -> String {
    let reads = 32 * TOPOLOGY_REFRESH_READ_BYTES;
    format!(
        r#"{{"schema":"fa.authority-topology/1","generation":{generation},"inventory_generation":{generation},
        "complete_inventory_generation":{generation},
        "scope":{{"tenant":1,"principal":2,"run":3,"branch":4,"authority":5,"purpose":"effect"}},
        "target":{{"adapter":10,"object":11,"contract_version":1,"expected_version":1,"generation":1}},
        "inventory_scope":{{"tenant":1,"principal":2,"purpose":1}},"family":"file-publication",
        "nodes":[{{"id":1,"kind":"actor"}},{{"id":2,"kind":"enforcer"}},{{"id":4,"kind":"sink"}}],
        "edges":[{{"id":1,"from":1,"to":2,"channel":"dispatch","route":"publication","provenance":101}},
            {{"id":2,"from":2,"to":4,"channel":"dispatch","route":"publication","provenance":102}}],
        "enforcers":[{{"node":2,"adapter":10,"contract_version":1,"generation":1,"provenance":102}}],
        "gates":[2],"check_edge_budget":{MAX_CHECK_EDGE_VISITS},"source_limits":{{"checks":32,"read_bytes":{reads}}}}}"#
    )
}

pub(super) fn configured_at(root: &Root, epoch: u64) -> Config {
    let mut config = configured(root);
    config.profile.delivery.total = 4096;
    config.programs = native_programs_at_epoch(root, epoch);
    config
}

fn history(config: &Config, root: &Root, previous: Option<u64>, next: u64) -> anchors::Selection {
    anchors::Options::from_paths(
        previous.map(|cut| {
            root.0
                .join(format!("history-{cut}.bin"))
                .display()
                .to_string()
        }),
        Some(
            root.0
                .join(format!("history-{next}.bin"))
                .display()
                .to_string(),
        ),
    )
    .unwrap()
    .admit(config, previous.is_some())
    .unwrap()
    .unwrap()
}

pub(super) fn creation(root: &Root) -> PathBuf {
    for name in ["initial.json", "live-1.json"] {
        fs::write(root.0.join(name), graph(1)).unwrap();
    }
    for name in ["initial-inventory.json", "inventory-1.json"] {
        fs::write(root.0.join(name), INVENTORY).unwrap();
    }
    let path = root.0.join("topology-create.json");
    fs::write(&path, format!(r#"{{"schema_version":"fa.mediated-create/2","topology_path":"{}","inventory_path":"{}","retain_checkpoint":"{}"}}"#,
        root.0.join("live-1.json").display(), root.0.join("inventory-1.json").display(),
        root.0.join("source-1.bin").display())).unwrap();
    path
}

pub(super) fn checkpoint(root: &Root, cut: u64) -> TopologyCheckpoint {
    let bytes = fs::read(root.0.join(format!("source-{cut}.bin"))).unwrap();
    let saved =
        TopologyCheckpoint::read_trusted(&mut Cursor::new(bytes), MAX_TOPOLOGY_CHECKPOINT_BYTES)
            .unwrap();
    assert_eq!(
        saved.history_anchor(),
        &archive::load(&root.0.join(format!("history-{cut}.bin"))).unwrap()
    );
    assert_eq!(
        saved.work().reserved_read_bytes,
        saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
    );
    saved
}

pub(super) fn recovery_profile(
    root: &Root,
    previous: u64,
    output: u64,
    generation: u64,
    live: bool,
) -> PathBuf {
    let saved = checkpoint(root, previous);
    let topology = root.0.join(format!("live-{generation}.json"));
    let inventory = root.0.join(format!("inventory-{generation}.json"));
    if live {
        fs::write(&topology, graph(generation)).unwrap();
        fs::write(&inventory, INVENTORY).unwrap();
    }
    let path = root.0.join(format!("topology-recover-{output}.json"));
    fs::write(&path, format!(r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":"{}","inventory_path":"{}"}},"source_checkpoint":"{}","next":{{"topology_path":"{}","inventory_path":"{}"}},"operation":{},"retain_checkpoint":"{}"}}"#,
        root.0.join("initial.json").display(), root.0.join("initial-inventory.json").display(),
        root.0.join(format!("source-{previous}.bin")).display(), topology.display(), inventory.display(),
        saved.last_operation() + 1, root.0.join(format!("source-{output}.bin")).display())).unwrap();
    path
}

fn human(
    profile: PeerProfile,
    request: u64,
    config: &Config,
    decision: ReviewDecision,
) -> std::thread::JoinHandle<ReviewPacket> {
    let store = config.store.clone();
    let bootstrap = config.profile.clone();
    let prior = if store.exists() {
        FileOversight::read_publication(&store, &bootstrap)
            .unwrap()
            .executions
    } else {
        0
    };
    std::thread::spawn(move || {
        let started = Instant::now();
        while !profile.socket(request).exists() {
            assert!(started.elapsed() < Duration::from_secs(20));
            pause(1);
        }
        let mut client = profile
            .connect_client_waiting(request, Duration::from_secs(10))
            .unwrap();
        let mut packet = None;
        loop {
            assert!(started.elapsed() < Duration::from_secs(30));
            match client.step().unwrap() {
                ReviewClientProgress::NeedsDecision => {
                    assert_eq!(
                        FileOversight::read_publication(&store, &bootstrap)
                            .unwrap()
                            .executions,
                        prior
                    );
                    packet = Some(client.packet().unwrap().clone());
                    client.respond(decision).unwrap();
                }
                ReviewClientProgress::Complete => return packet.unwrap(),
                _ => pause(1),
            }
        }
    })
}

fn run<F>(
    root: &Root,
    config: Config,
    native: Inputs,
    request: u64,
    history: &anchors::Selection,
    topology: &mediated::Selection,
    mode: finish::Intent,
    decision: ReviewDecision,
    time: F,
) -> (Result<(), String>, WireResponse, ReviewPacket, Vec<u8>)
where
    F: FnMut() -> ElapsedTick,
{
    run_with_publication(
        root, config, native, request, history, topology, None, mode, decision, time,
    )
}

fn run_with_publication<F>(
    root: &Root,
    config: Config,
    native: Inputs,
    request: u64,
    history: &anchors::Selection,
    topology: &mediated::Selection,
    publication: Option<&PublicationProfile>,
    mode: finish::Intent,
    decision: ReviewDecision,
    time: F,
) -> (Result<(), String>, WireResponse, ReviewPacket, Vec<u8>)
where
    F: FnMut() -> ElapsedTick,
{
    let (mut actor, reviewer) = profiles(root, &config);
    actor.request = request;
    let (sender, receiver) = mpsc::channel();
    let client = actor_thread(actor.clone(), receiver);
    let review = human(reviewer.clone(), request, &config, decision);
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    let result = serve_lifecycle_with_topology(
        config,
        (&actor, &reviewer),
        native,
        (history.input().is_some(), publication, None, mode),
        Services {
            operator: None,
            precheck: None,
            history: Some(history),
            evaluation: None,
        },
        Some(topology),
        time,
        &mut output,
    );
    let packet = review.join().unwrap();
    let response = client.join().unwrap();
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(request).exists());
    (result, response, packet, output.bytes)
}

fn executed(response: &WireResponse) -> bool {
    matches!(
        &response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    )
}

#[test]
fn native_messages_and_finish_publish_under_fresh_topology_and_keep_exact_pairs() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let retained = history(&config, &root, None, 1);
    let selected =
        mediated::Selection::read(&config, &creation(&root), false, Some(&retained), None).unwrap();
    let (result, response, first, _) = run(
        &root,
        config,
        native,
        91,
        &retained,
        &selected,
        finish::Intent::Existing,
        ReviewDecision::Approve,
        || ElapsedTick(1000),
    );
    result.unwrap();
    assert!(executed(&response));
    assert_eq!(
        ReleaseFrame::decode(&first.action().spec().payload)
            .unwrap()
            .message(),
        Some("A")
    );
    let mut saved = checkpoint(&root, 1);
    assert!(saved.available());
    assert!(saved.work().checks >= 2);
    let mut charged = first.action().spec().units;
    for cut in [2, 3] {
        // One original withdrawal+Fence and one explicit newer graph each
        // advance authority. The helpers are independently configured for it.
        let epoch = saved.minimum().authority_epoch + 3;
        let config = configured_at(&root, epoch);
        let mut native = inputs(&root, &config);
        native.generation = 8;
        let store = config.store.clone();
        let profile = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let retained = history(&config, &root, Some(cut - 1), cut);
        let path = recovery_profile(&root, cut - 1, cut, cut, true);
        let selected =
            mediated::Selection::read(&config, &path, true, Some(&retained), None).unwrap();
        let mode = if cut == 2 {
            finish::Intent::Continue(91)
        } else {
            finish::Intent::Finish(92)
        };
        let (result, response, packet, _) = run(
            &root,
            config,
            native,
            90 + cut,
            &retained,
            &selected,
            mode,
            ReviewDecision::Approve,
            || ElapsedTick(1000 + cut),
        );
        result.unwrap();
        assert!(executed(&response));
        let frame = ReleaseFrame::decode(&packet.action().spec().payload).unwrap();
        assert_eq!(frame.is_finish(), cut == 3);
        assert_eq!(packet.action().spec().policy_epoch, epoch);
        charged += packet.action().spec().units;
        let after =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 8)
                .unwrap();
        assert_eq!(
            after.numerical.numerical.position, 8,
            "Finish must never resample"
        );
        assert_eq!(after.numerical.numerical.sampled_draws, 4);
        assert_eq!(after.publication.executions, cut);
        assert_eq!(after.publication.payload, b"AA");
        assert_eq!(after.publication.control.ledger.charged, charged);
        let current = checkpoint(&root, cut);
        assert!(current.work().checks >= saved.work().checks + 2);
        assert!(current.last_operation() > saved.last_operation());
        assert_eq!(current.expected().graph().spec().generation, cut);
        saved = current;
    }
}

fn pending(root: &Root, extra_after_capture: bool) -> (Config, Inputs) {
    pending_selected(root, extra_after_capture, false)
}

pub(super) fn pending_selected(
    root: &Root,
    extra_after_capture: bool,
    evaluated: bool,
) -> (Config, Inputs) {
    retained_source_owner(
        root,
        extra_after_capture,
        evaluated,
        |host, _, config, native| {
            let revision = host.revision();
            host.refresh_file_source(revision, &mut config.source, ElapsedTick(1000))
                .unwrap();
            let numerical = host.decoder_inspection().unwrap().numerical;
            let command = FileTextGenerationCommand::new(
                native.generation,
                numerical.actor_revision,
                numerical.position,
                native.request.clone(),
            )
            .unwrap();
            let revision = host.revision();
            host.begin_decoder_text(revision, command).unwrap();
            let revision = host.revision();
            host.advance_decoder_generation(revision, native.generation, 0)
                .unwrap();
            assert_eq!(host.decoder_inspection().unwrap().numerical.position, 1);
        },
    )
}

fn retained_source_owner(
    root: &Root,
    extra_after_capture: bool,
    evaluated: bool,
    prepare: impl FnOnce(&mut FileOversight, &FileHumanReviewer, &mut Config, &Inputs),
) -> (Config, Inputs) {
    let mut config = configured_at(root, 0);
    let native = inputs(root, &config);
    let retained = history(&config, root, None, 1);
    let selected =
        mediated::Selection::read(&config, &creation(root), false, Some(&retained), None).unwrap();
    let mut custody = mediated::Custody::admit(&config, &selected, Some(&retained)).unwrap();
    let mut control = Control::new(&config, 91, None).unwrap();
    let deadline = Deadline {
        logical: ElapsedTick(10_000),
        started: Instant::now(),
        wall: Duration::from_secs(10),
    };
    let profile = bootstrap::selection(&config, &native, None).unwrap();
    let evaluation = evaluated.then(|| {
        let (actor, _) = profiles(root, &config);
        evaluation_tests::selected(root, &config, &actor, std::process::id() + 100_000).0
    });
    let (host, reviewer, role) = custody
        .start(
            &config,
            &native,
            profile,
            evaluation.as_ref(),
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
    let (_, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    assert_eq!(role.is_some(), evaluated);
    let mut driver = FileSupervisedDriver::new(supervisor);
    custody.attach(&mut driver).unwrap();
    assert!(
        mediated::certify(&mut driver, &mut control, &reviewer, &deadline, &mut || {
            ElapsedTick(1000)
        })
        .unwrap()
    );
    prepare(
        &mut driver.supervisor_mut().host_mut().unwrap(),
        &reviewer,
        &mut config,
        &native,
    );
    custody.retain_driver(&driver, Ok(())).unwrap();
    if extra_after_capture {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(1001)).unwrap();
    }
    drop(driver);
    config.programs = native_programs_at_epoch(root, 3);
    (config, native)
}

#[test]
fn original_pending_generation_resumes_without_duplicate_work_and_still_needs_human_approval() {
    for approve in [false, true] {
        let root = Root::new();
        let (config, native) = pending(&root, false);
        let before = checkpoint(&root, 1);
        let store = config.store.clone();
        let profile = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let retained = history(&config, &root, Some(1), 2);
        let selected = mediated::Selection::read(
            &config,
            &recovery_profile(&root, 1, 2, 2, true),
            true,
            Some(&retained),
            None,
        )
        .unwrap();
        let (result, response, packet, _) = run(
            &root,
            config,
            native,
            91,
            &retained,
            &selected,
            finish::Intent::Existing,
            if approve {
                ReviewDecision::Approve
            } else {
                ReviewDecision::Reject
            },
            || ElapsedTick(1001),
        );
        result.unwrap();
        assert_eq!(executed(&response), approve);
        assert_eq!(packet.action().spec().policy_epoch, 3);
        let after =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
                .unwrap();
        assert_eq!(after.text.generation_revision(), 4);
        assert_eq!(after.numerical.numerical.position, 4);
        assert_eq!(after.numerical.numerical.sampled_draws, 2);
        assert_eq!(after.publication.executions, u64::from(approve));
        assert!(checkpoint(&root, 2).work().checks > before.work().checks);
        assert_eq!(checkpoint(&root, 1), before);
    }
}

#[test]
fn expired_native_receipt_keeps_the_original_source_reference_without_opening_next_files() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let retained = history(&config, &root, None, 1);
    let selected =
        mediated::Selection::read(&config, &creation(&root), false, Some(&retained), None).unwrap();
    let (result, response, _, original) = run(
        &root,
        config,
        native,
        91,
        &retained,
        &selected,
        finish::Intent::Existing,
        ReviewDecision::Approve,
        || ElapsedTick(1000),
    );
    result.unwrap();
    assert!(executed(&response));
    let before = checkpoint(&root, 1);
    let mut config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let store = config.store.clone();
    let profile = config.profile.clone();
    let decoder = native.decoder.clone();
    let tokenizer = native.tokenizer.clone();
    let numerical =
        FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
            .unwrap();
    let retained = history(&config, &root, Some(1), 2);
    let selected = mediated::Selection::read(
        &config,
        &recovery_profile(&root, 1, 2, 2, false),
        true,
        Some(&retained),
        None,
    )
    .unwrap();
    config.programs.clear();
    for name in ["evidence.json", "live-1.json", "inventory-1.json"] {
        fs::remove_file(root.0.join(name)).unwrap();
    }
    let (actor, reviewer) = profiles(&root, &config);
    let (sender, receiver) = mpsc::channel();
    let client = actor_thread(actor.clone(), receiver);
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    serve_lifecycle_with_topology(
        config,
        (&actor, &reviewer),
        native,
        (true, None, None, finish::Intent::Existing),
        Services {
            operator: None,
            precheck: None,
            history: Some(&retained),
            evaluation: None,
        },
        Some(&selected),
        || ElapsedTick(20_000),
        &mut output,
    )
    .unwrap();
    assert!(executed(&client.join().unwrap()));
    assert_eq!(output.bytes, original);
    let after =
        FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
            .unwrap();
    assert_eq!(after.numerical.numerical, numerical.numerical.numerical);
    assert_eq!(after.publication.executions, 1);
    assert_eq!(
        after.publication.control.ledger.charged,
        numerical.publication.control.ledger.charged
    );
    let saved = checkpoint(&root, 2);
    assert_eq!(
        saved.history_anchor().revision(),
        before.history_anchor().revision() + 1
    );
    assert_eq!(saved.work(), before.work());
    assert_eq!(saved.last_operation(), before.last_operation());
    assert!(!saved.available());
    assert!(!root.0.join("live-2.json").exists());
    assert!(!reviewer.socket(91).exists());
}

#[test]
fn changed_topology_after_human_approval_prevents_the_actual_native_effect() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let retained = history(&config, &root, None, 1);
    let selected =
        mediated::Selection::read(&config, &creation(&root), false, Some(&retained), None).unwrap();
    let store = config.store.clone();
    let profile = config.profile.clone();
    let mut changed = false;
    let (result, response, _, _) = run(
        &root,
        config,
        native,
        91,
        &retained,
        &selected,
        finish::Intent::Existing,
        ReviewDecision::Approve,
        || {
            if !changed
                && FileOversight::read_publication(&store, &profile)
                    .is_ok_and(|state| state.control.ledger.charged != 0 && state.executions == 0)
            {
                fs::write(root.0.join("live-1.json"), graph(2)).unwrap();
                changed = true;
            }
            ElapsedTick(1000)
        },
    );
    assert!(changed, "{result:?}");
    assert!(!executed(&response));
    let state = FileOversight::read_publication(&store, &profile).unwrap();
    assert_eq!(state.executions, 0);
    assert!(state.payload.is_empty());
    let saved = checkpoint(&root, 1);
    assert!(!saved.available());
    assert!(saved.work().checks >= 2);
    assert_eq!(
        saved.expected().graph().spec().generation,
        1,
        "changed source is never silently adopted"
    );
}

#[test]
fn missing_next_source_retains_the_exact_fence_pair_for_a_corrected_live_restart() {
    let root = Root::new();
    let (config, native) = pending(&root, false);
    let before = checkpoint(&root, 1);
    let retained = history(&config, &root, Some(1), 2);
    let path = recovery_profile(&root, 1, 2, 2, false);
    let selected = mediated::Selection::read(&config, &path, true, Some(&retained), None).unwrap();
    let (actor, reviewer) = profiles(&root, &config);
    let mut output = Vec::new();
    assert!(
        serve_lifecycle_with_topology(
            config,
            (&actor, &reviewer),
            native,
            (true, None, None, finish::Intent::Existing),
            Services {
                operator: None,
                precheck: None,
                history: Some(&retained),
                evaluation: None
            },
            Some(&selected),
            || ElapsedTick(1001),
            &mut output
        )
        .is_err()
    );
    assert!(output.is_empty());
    let fenced = checkpoint(&root, 2);
    assert_eq!(
        fenced.history_anchor().revision(),
        before.history_anchor().revision() + 1
    );
    assert_eq!(fenced.work(), before.work());
    assert_eq!(fenced.last_operation(), before.last_operation());
    assert!(!fenced.available());
    let config = configured_at(&root, fenced.minimum().authority_epoch + 2);
    let native = inputs(&root, &config);
    let retained = history(&config, &root, Some(2), 3);
    let selected = mediated::Selection::read(
        &config,
        &recovery_profile(&root, 2, 3, 2, true),
        true,
        Some(&retained),
        None,
    )
    .unwrap();
    let (result, response, _, _) = run(
        &root,
        config,
        native,
        91,
        &retained,
        &selected,
        finish::Intent::Existing,
        ReviewDecision::Approve,
        || ElapsedTick(1002),
    );
    result.unwrap();
    assert!(executed(&response));
    assert!(checkpoint(&root, 3).work().checks > fenced.work().checks);
}

#[test]
fn incomplete_source_cut_changed_guards_and_replay_deadline_refuse_before_any_fence() {
    for failure in ["prefix", "guards", "deadline"] {
        let root = Root::new();
        let (mut config, native) = pending(&root, failure == "prefix");
        if failure == "guards" {
            config.source_policy.freshness =
                fa_reference::action::consequence::oversight::policy_state::StateFreshness::new(1)
                    .unwrap();
        }
        let retained = history(&config, &root, Some(1), 2);
        let selected = mediated::Selection::read(
            &config,
            &recovery_profile(&root, 1, 2, 2, true),
            true,
            Some(&retained),
            None,
        )
        .unwrap();
        let before = fs::read(config.store.join("delivery.bin")).unwrap();
        let store = config.store.clone();
        let (actor, reviewer) = profiles(&root, &config);
        let mut calls = 0;
        let mut output = Vec::new();
        let result = serve_lifecycle_with_topology(
            config,
            (&actor, &reviewer),
            native,
            (true, None, None, finish::Intent::Existing),
            Services {
                operator: None,
                precheck: None,
                history: Some(&retained),
                evaluation: None,
            },
            Some(&selected),
            || {
                calls += 1;
                ElapsedTick(if failure == "deadline" && calls > 3 {
                    100_000
                } else {
                    1001
                })
            },
            &mut output,
        );
        assert!(result.is_err(), "{failure}");
        if failure == "deadline" {
            assert_eq!(calls, 4, "deadline follows an original replay event");
        }
        assert_eq!(
            fs::read(store.join("delivery.bin")).unwrap(),
            before,
            "{failure}"
        );
        assert!(output.is_empty());
        assert!(!root.0.join("history-2.bin").exists());
        assert!(!root.0.join("source-2.bin").exists());
        assert!(!reviewer.socket(91).exists());
    }
}

fn stopping(reviewer: &PeerProfile) -> std::thread::JoinHandle<StopControlReceipt> {
    let mut client = reviewer.connect_stop_client(91).unwrap();
    std::thread::spawn(move || {
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(10));
            match client.step().unwrap() {
                StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                StopClientProgress::Complete => return client.receipt().unwrap(),
                _ => pause(1),
            }
        }
    })
}

#[test]
fn original_recovery_stop_retains_both_archives_even_after_its_acknowledgment_deadline() {
    for late in [false, true] {
        let root = Root::new();
        let (mut config, native) = pending(&root, false);
        let before = checkpoint(&root, 1);
        let retained = history(&config, &root, Some(1), 2);
        let selected = mediated::Selection::read(
            &config,
            &recovery_profile(&root, 1, 2, 2, false),
            true,
            Some(&retained),
            None,
        )
        .unwrap();
        let (_, reviewer) = profiles(&root, &config);
        let mut control = Control::new(&config, 91, Some(&reviewer)).unwrap();
        let client = stopping(&reviewer);
        let store = config.store.clone();
        let profile = config.profile.clone();
        config.programs.clear();
        fs::remove_file(root.0.join("evidence.json")).unwrap();
        let mut custody = mediated::Custody::admit(&config, &selected, Some(&retained)).unwrap();
        let original = bootstrap::selection(&config, &native, None).unwrap();
        let deadline = Deadline {
            logical: ElapsedTick(10_000),
            started: Instant::now(),
            wall: Duration::from_secs(10),
        };
        let error = custody
            .start(
                &config,
                &native,
                original,
                None,
                &mut control,
                &deadline,
                &mut || {
                    let stopped = FileOversight::read_publication(&store, &profile)
                        .is_ok_and(|state| state.stop.is_some());
                    ElapsedTick(if late && stopped { 20_000 } else { 1001 })
                },
            )
            .expect_err("sealed recovery Stop issues no live owner");
        assert!(
            error.starts_with("native admission Stop acknowledged"),
            "{error}"
        );
        assert!(client.join().unwrap().acknowledged());
        let stopped = checkpoint(&root, 2);
        assert_eq!(
            stopped.history_anchor().revision(),
            before.history_anchor().revision() + 2
        );
        assert_eq!(stopped.work(), before.work());
        assert_eq!(stopped.last_operation(), before.last_operation());
        assert!(!stopped.available());
        assert!(!root.0.join("live-2.json").exists());
        assert!(
            late == error.contains("after native recovery Stop application"),
            "{error}"
        );
    }
}

#[test]
fn a_stop_after_the_fence_is_recorded_before_any_live_source_and_kept_in_both_archives() {
    // Late: the start runs out of time before the live source is bound.
    for (stop, late) in [(true, false), (true, true), (false, false), (false, true)] {
        let root = Root::new();
        let (config, native) = pending(&root, false);
        let before = checkpoint(&root, 1);
        let retained = history(&config, &root, Some(1), 2);
        let selected = mediated::Selection::read(
            &config,
            &recovery_profile(&root, 1, 2, 2, true),
            true,
            Some(&retained),
            None,
        )
        .unwrap();
        let (_, reviewer) = profiles(&root, &config);
        let mut control = Control::new(&config, 91, Some(&reviewer)).unwrap();
        let mut custody = mediated::Custody::admit(&config, &selected, Some(&retained)).unwrap();
        let original = bootstrap::selection(&config, &native, None).unwrap();
        let deadline = Deadline {
            logical: ElapsedTick(10_000),
            started: Instant::now(),
            wall: Duration::from_secs(20),
        };
        let mut time = || ElapsedTick(1001);
        let (mut host, human, _) = custody
            .start(
                &config,
                &native,
                original,
                None,
                &mut control,
                &deadline,
                &mut time,
            )
            .unwrap();
        let fenced = host.revision();
        assert_eq!(fenced, before.history_anchor().revision() + 1);
        let client = stop.then(|| stopping(&reviewer));
        let mut time = || ElapsedTick(if late { 20_000 } else { 1001 });
        let bound = custody.bind_live(
            &config,
            &mut host,
            &human,
            &mut control,
            &deadline,
            &mut time,
        );
        let Some(client) = client else {
            // Nobody called: the same start binds its live source, if it is in time.
            assert_eq!(bound.is_err(), late, "{bound:?}");
            assert!(host.inspect().stop.is_none());
            assert_eq!(host.revision(), fenced + u64::from(!late));
            continue;
        };
        let error = custody
            .retain(&host, bound)
            .expect_err("a stopped owner must not go live");
        assert!(
            error.starts_with("native Stop acknowledged")
                && error.contains("terminated before live source binding"),
            "{error}"
        );
        assert!(!error.contains("failed"), "{error}");
        assert!(client.join().unwrap().drained());
        let state = host.inspect();
        assert_eq!(state.stop.as_ref().unwrap().request().operation, 91);
        let saved = checkpoint(&root, 2);
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(saved.work(), before.work());
        assert_eq!(saved.last_operation(), before.last_operation());
        assert!(!saved.available());
    }
}

#[test]
fn poisoned_native_persistence_cannot_export_the_last_healthy_cut_as_current_custody() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let retained = history(&config, &root, None, 1);
    let selected =
        mediated::Selection::read(&config, &creation(&root), false, Some(&retained), None).unwrap();
    let mut custody = mediated::Custody::admit(&config, &selected, Some(&retained)).unwrap();
    let mut control = Control::new(&config, 91, None).unwrap();
    let deadline = Deadline {
        logical: ElapsedTick(10_000),
        started: Instant::now(),
        wall: Duration::from_secs(10),
    };
    let original = bootstrap::selection(&config, &native, None).unwrap();
    let (host, reviewer, _) = custody
        .start(
            &config,
            &native,
            original,
            None,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
    let (_, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    custody.attach(&mut driver).unwrap();
    assert!(
        mediated::certify(&mut driver, &mut control, &reviewer, &deadline, &mut || {
            ElapsedTick(1000)
        })
        .unwrap()
    );
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let sentinel = b"independent staging custody blocks replacement";
    fs::write(config.store.join("delivery.pending"), sentinel).unwrap();
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        assert!(host.observe_time(revision, ElapsedTick(1001)).is_err());
        assert!(host.storage_failure().is_some());
    }
    assert!(custody.retain_driver(&driver, Ok(())).is_err());
    assert!(!root.0.join("history-1.bin").exists());
    assert!(!root.0.join("source-1.bin").exists());
    assert_eq!(
        fs::read(config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(config.store.join("delivery.pending")).unwrap(),
        sentinel
    );
}

#[test]
fn topology_grammar_refuses_missing_custody_and_unsupported_compositions_before_file_reads() {
    let base: Vec<_> = [
        "serve-create",
        "missing-config",
        "missing-actor",
        "missing-reviewer",
        "--native-text",
        "missing-recipe",
        "--topology-profile",
        "missing-topology",
        "--retain-history-anchor",
        "new-history",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert!(mediated::take_option(&base).unwrap().1.is_some());
    for pair in [
        ["--andon", "accounting"],
        ["--evaluator-profile", "evaluator"],
        ["--operator-profile", "operator"],
        ["--tower-generation", "41"],
        ["--governor-profile", "governor"],
        ["--topology-profile", "duplicate"],
    ] {
        let mut args = base.clone();
        args.extend(pair.into_iter().map(str::to_owned));
        let error = command_with_clock(
            &args,
            None,
            || panic!("unsupported grammar sampled time"),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(error.starts_with("native topology requires"), "{error}");
    }
    let mut evaluated = base.clone();
    evaluated
        .extend(["--andon", "accounting", "--evaluator-profile", "evaluator"].map(str::to_owned));
    let (remaining, source) = mediated::take_option(&evaluated).unwrap();
    assert!(source.is_some());
    assert!(evaluation::take_options(&remaining).unwrap().1.is_some());
    assert!(mediated::take_option(&base[..base.len() - 2]).is_err());
    let mut open = base;
    open[0] = "serve-open".into();
    assert!(mediated::take_option(&open).is_err());
    open.extend(["--history-anchor".into(), "old-history".into()]);
    assert!(mediated::take_option(&open).is_ok());
    let mut evaluated = open.clone();
    evaluated
        .extend(["--andon", "accounting", "--evaluator-profile", "evaluator"].map(str::to_owned));
    assert!(mediated::take_option(&evaluated).is_err());
    evaluated.extend(["--evaluation-recovery", "floors"].map(str::to_owned));
    let (remaining, _) = mediated::take_option(&evaluated).unwrap();
    assert!(evaluation::take_options(&remaining).unwrap().1.is_some());
    for index in (4..=evaluated.len()).step_by(2) {
        let mut args = evaluated.clone();
        args.insert(index, "--evaluate-only".into());
        let (remaining, source) = mediated::take_option(&args).unwrap();
        assert!(source.is_some());
        assert!(evaluation::take_options(&remaining).unwrap().1.is_some());
    }
    evaluated.push("--evaluate-only".into());
    let mut direct = evaluated.clone();
    direct.extend(["--recovery-requirements".into(), "historical-policy".into()]);
    let (remaining, _) = mediated::take_option(&direct).unwrap();
    assert!(evaluation::take_options(&remaining).unwrap().1.is_some());
    direct.retain(|value| value != "--evaluate-only");
    assert!(mediated::take_option(&direct).is_err());
    for extra in [vec!["--after-message", "91"], vec!["--evaluate-only"]] {
        let mut bad = evaluated.clone();
        bad.extend(extra.into_iter().map(str::to_owned));
        assert!(mediated::take_option(&bad).is_err());
    }
    open.extend([
        "--after-message".into(),
        "91".into(),
        "--finish-after-message".into(),
        "91".into(),
    ]);
    assert!(mediated::take_option(&open).is_err());
}

#[path = "topology/policy_replay.rs"]
pub(super) mod policy_replay;

#[path = "topology/publication.rs"]
mod publication;

#[path = "topology/abandonment.rs"]
mod abandonment;
pub(super) use abandonment::{POLICY as DIRECT_POLICY, replaced_policy_history};

#[path = "topology/reconciliation.rs"]
mod reconciliation;

#[path = "topology/credibility.rs"]
mod credibility;

#[path = "topology/narrowing.rs"]
mod narrowing;

pub(super) fn write_supervisor(root: &Root, config: &Config) -> PathBuf {
    let supervisor = root.0.join("supervisor.json");
    let template = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json"
    ));
    let document = template
        .replace(
            "/operator/publication-store",
            config.store.to_str().unwrap(),
        )
        .replace(
            "/operator/evidence.json",
            config.source.path().to_str().unwrap(),
        )
        .replace("696e697469616c", "");
    fs::write(&supervisor, document).unwrap();
    let decoded = Config::read(&supervisor).unwrap();
    crate::config::assert_oversight_profiles_eq(&decoded.profile, &config.profile);
    assert_eq!(decoded.source_policy, config.source_policy);
    assert_eq!(decoded.store, config.store);
    assert_eq!(decoded.source.path(), config.source.path());
    supervisor
}
