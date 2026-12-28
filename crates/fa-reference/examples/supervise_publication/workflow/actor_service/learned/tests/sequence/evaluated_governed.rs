//! Independent evaluation and policy governance on one resident learned owner.
//! Real peers, numerical promotion, old-case labels and anchored recovery test
//! composition; these imported fixtures do not establish model qualification.
#[path = "evaluated_governed/credibility.rs"]
mod credibility;
#[path = "evaluated_governed/promotions.rs"]
mod promotions;

use super::super::super::evaluation_tests::{
    accounting_file, field as evaluation_field, joint_accounting_file, number, peer_file, read_json,
};
use super::super::super::mediated_topology as topology_fixture;
use super::*;
use crate::workflow::actor_service::{
    andon_settings, evaluator,
    learned::{
        anchors as archive, evaluation as accounting_selection, topology as topology_custody,
    },
};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::FileAndonRecoveryRequirements;
use fa_reference::action::consequence::delivery::{
    EndpointOutcome,
    persistent::observed::{
        driver::topology::checkpoint::TopologyCheckpoint,
        mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
    },
};
use std::{
    os::unix::fs::MetadataExt,
    process::{Command as ProcessCommand, Stdio},
    sync::atomic::AtomicU64,
};

const GOVERNOR_ROOT: &str = "FA_EVALUATED_LEARNED_GOVERNOR_ROOT";
const GOVERNOR_EPOCH: &str = "FA_EVALUATED_LEARNED_GOVERNOR_EPOCH";
const GOVERNOR_TEST: &str = "workflow::actor_service::learned::tests::resident_sequence::governor::evaluated_governed::independent_governor_process";
const EVALUATOR_TEST: &str =
    "workflow::actor_service::learned::tests::resident_sequence::evaluation::evaluator_process";

struct IndependentPeer(Child);
impl IndependentPeer {
    fn governor(root: &Root, epoch: u64) -> Self {
        Self(
            ProcessCommand::new(std::env::current_exe().unwrap())
                .args(["--exact", GOVERNOR_TEST, "--nocapture"])
                .env(GOVERNOR_ROOT, &root.0)
                .env(GOVERNOR_EPOCH, epoch.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap(),
        )
    }
    fn evaluator(root: &Root, mode: &str) -> Self {
        Self(
            ProcessCommand::new(std::env::current_exe().unwrap())
                .args(["--exact", EVALUATOR_TEST, "--nocapture"])
                .env("FA_RESIDENT_LEARNED_EVALUATOR_ROOT", &root.0)
                .env("FA_RESIDENT_LEARNED_EVALUATOR_MODE", mode)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap(),
        )
    }
    fn finish(&mut self) {
        let started = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                assert!(status.success(), "independent peer failed: {status}");
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "independent peer timed out"
            );
            crate::workflow::pause(1);
        }
    }
}
impl Drop for IndependentPeer {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[test]
fn independent_governor_process() {
    let Some(root) = std::env::var_os(GOVERNOR_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    let epoch = std::env::var(GOVERNOR_EPOCH).unwrap();
    wait(&root.join("ready"));
    let selected = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let scope = live_governor::protocol::scope_json(selected.scope);
    let inspected = exchange(
        &root,
        "get.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"1"}}"#
        ),
    );
    let cut = known(&inspected, "inspect");
    assert_eq!(field(cut, "authority_epoch").as_str(), Some(epoch.as_str()));
    assert!(
        !root.join("evidence.json").exists(),
        "campaign must use original retained closures"
    );
    let reviewed = exchange(
        &root,
        "review.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"policy-replay","operation":"{CAMPAIGN}","expected":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{},"policy_generation":"1"}},"candidate":{{"schema_version":"fa.policy-replay-request/1","expected_policy_generation":1,"limits":{{"cases":16,"input_bytes":1048576,"output_bytes":65536}},"candidate":{{"generation":2,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":256}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}}}}}}"#,
            live_governor::protocol::json(field(cut, "journal_revision")),
            live_governor::protocol::json(field(cut, "control_sequence")),
            live_governor::protocol::json(field(cut, "authority_epoch")),
        ),
    );
    let review = known(&reviewed, "review");
    let report = field(review, "reviewed_report").as_str().unwrap();
    let decoded = json(report.as_bytes());
    let replay = field(field(&decoded, "knowledge"), "value");
    assert_eq!(field(replay, "case_count").as_u64(), Some(2));
    assert_eq!(field(field(replay, "cut"), "executions").as_u64(), Some(1));
    assert_eq!(field(replay, "requires_shadow").as_bool(), Some(false));
    assert!(
        field(replay, "newly_reviewable")
            .as_array()
            .unwrap()
            .is_empty()
    );
    let approved = exchange(
        &root,
        "approve.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"promote","phase":"approve","campaign":"{CAMPAIGN}","expected_journal_revision":{},"reviewed_report":{},"accept_newly_reviewable":false}}"#,
            live_governor::protocol::json(field(review, "journal_revision")),
            live_governor::protocol::quote(report),
        ),
    );
    let approval = known(&approved, "approve");
    assert_eq!(field(approval, "approval").as_str(), Some("delegated"));
    assert_eq!(field(approval, "effect_authority").as_bool(), Some(false));
    assert_eq!(field(approval, "policy_changed").as_bool(), Some(false));
    write_complete(
        &root.join("approved"),
        live_governor::protocol::json(&approved),
    );
}

fn evaluation_profile(root: &Root, actor: &Profile, pid: u32, candidates: u32) -> PathBuf {
    let path = peer_file(root, actor, pid);
    let original = fs::read_to_string(&path).unwrap();
    assert!(original.contains("\"candidate_limit\":2"));
    fs::write(
        &path,
        original
            .replace(
                "\"candidate_limit\":2",
                &format!("\"candidate_limit\":{candidates}"),
            )
            .replace("\"runtime_ms\":15000", "\"runtime_ms\":45000"),
    )
    .unwrap();
    path
}

fn selection(root: &Root, accounting: &Path, peer: &Path) -> accounting_selection::Selection {
    let (_, selected) = accounting_selection::take_sequence_options(
        &[
            "serve-learned-generated".into(),
            "config".into(),
            "sequence".into(),
            "reviewer".into(),
            "--andon".into(),
            accounting.display().to_string(),
            "--evaluator-profile".into(),
            peer.display().to_string(),
            "--retain-history-anchor".into(),
            root.0.join("final.anchor").display().to_string(),
        ],
        None,
    )
    .unwrap();
    selected.unwrap().read().unwrap()
}

/// Actor deadlines and evaluator stamps share the real command clock. Each
/// authenticated actor still waits for the independently controlled barriers.
fn poll_live(
    peers: &mut Peers,
    root: &Root,
    admitted: bool,
    decisions: [Option<ReviewDecision>; 3],
) {
    for (index, decision) in decisions.into_iter().enumerate() {
        if peers.profiles[index].socket.exists() {
            peers.seen_actor[index] = true;
            if peers.actors[index].is_none() && (index == 0 || admitted) {
                let actor = peers::actor(
                    peers.profiles[index].clone(),
                    peers.release[index],
                    peers.due,
                    peers::Behavior::Observe,
                );
                let marker = root
                    .0
                    .join(format!("actor-{}.finished", peers.profiles[index].request));
                peers.actors[index] = Some(thread::spawn(move || {
                    let response = actor.join().unwrap();
                    fs::write(marker, b"original terminal actor outcome").unwrap();
                    response
                }));
            }
        }
        if peers
            .reviewer
            .socket(peers.profiles[index].request)
            .exists()
        {
            peers.seen_human[index] = true;
            if peers.humans[index].is_none() {
                if let Some(decision) = decision {
                    peers.humans[index] = Some(peers::human(
                        peers.reviewer.clone(),
                        peers.profiles[index].request,
                        decision,
                    ));
                }
            }
        }
    }
}

/// Produce a genuinely accounted and campaign-guarded first Message. The old
/// evaluator/governor are dropped; the live suffix must issue new original roles
/// from this independently retained history, without installing another guard.
fn first_message(
    root: &Root,
    config: &mut Config,
    entries: &mut [resident::Entry],
    selected: &accounting_selection::Selection,
    governor: &live_governor::Settings,
    topology: Option<&Path>,
) -> (PathBuf, FileDeliverySnapshot) {
    entries[0].loaded.creation_campaigns = Some(governor.campaign_requirement());
    entries[0].loaded.expected_campaigns = Some(governor.campaign_requirement());
    let anchor = root.0.join("accounted-campaign-first.anchor");
    entries[0].loaded.anchor_output = Some(anchor.clone());
    topology_custody::admit(
        config,
        &mut entries[0].loaded,
        topology,
        topology_custody::Mode::Create,
    )
    .unwrap();
    let limit = deadline();
    let first = &entries[0].loaded;
    let mut control = Control::new(config, first.request, None).unwrap();
    let (started, old_evaluator) = selected
        .start(config, first, false, &mut control, &limit, &mut || {
            ElapsedTick(1000)
        })
        .unwrap();
    let topology_custody::Started {
        custody: (host, reviewer, observer, identity),
        source,
        output,
    } = started;
    assert!(observer.is_none() && identity.is_none());
    let settings = andon_settings::Settings::read(&root.0.join("andon.json")).unwrap();
    assert_eq!(host.joint_credibility_policy().unwrap(), settings.joint);
    assert!(host.held_out_joint_policy().unwrap().is_none());
    drop(old_evaluator);
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    topology_custody::attach(&mut driver, source).unwrap();
    topology_custody::certify(&mut driver, &limit, &mut || ElapsedTick(1000)).unwrap();
    assert!(
        generate(
            &mut driver,
            &reviewer,
            config,
            &mut control,
            &limit,
            &mut || ElapsedTick(1000)
        )
        .unwrap()
    );
    submit(&mut driver, &mut wire, config, first, &limit, &mut || {
        ElapsedTick(1000)
    })
    .unwrap();
    let (mut driver, history) = native::review_current(config, first, &reviewer, driver, &limit);
    let human = native::approve(&mut driver, config, &reviewer, first.request);
    native::publish(&mut driver, config, &human);
    assert!(executed(&mut wire, first.request));
    let retiring = Instant::now();
    while !driver.retire_completed_request(first.request).unwrap() {
        assert!(retiring.elapsed() < Duration::from_secs(1));
        crate::workflow::pause(1);
    }
    let before = {
        let host = driver.supervisor().host().unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
        assert_eq!(host.credibility_report().unwrap().revision, 1);
        assert_eq!(host.andon_ledger().unwrap().windows().len(), 1);
        archive::export_acknowledged(&host.history_anchor().unwrap(), &anchor).unwrap();
        host.inspect()
    };
    assert!(topology_custody::retain(output.as_ref(), &driver, None).is_none());
    if topology.is_some() {
        let saved = topology_fixture::checkpoint(root, 1);
        assert_eq!(saved.work().checks, 2);
        assert_eq!(saved.history_anchor(), &archive::load(&anchor).unwrap());
    }
    drop(history);
    drop(wire);
    assert_eq!(cleanup(driver, 1000, 1), 0);
    (anchor, before)
}

fn recovery_inputs(root: &Root, args: &mut Vec<String>, paths: &[PathBuf], anchor: &Path) {
    let host = json(&fs::read(root.0.join("command-host.json")).unwrap());
    let effective = live_governor::protocol::json(field(&host, "policy"));
    for path in paths.iter().skip(1) {
        let original = fs::read_to_string(path).unwrap();
        fs::write(path, format!(
            r#"{{"schema":"fa.learned-recovery-policy/2","effective_policy":{effective},"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"recipe":{original}}}"#
        )).unwrap();
    }
    let manifest = root.0.join("sequence.json");
    let original = json(&fs::read(&manifest).unwrap());
    let rows = field(&original, "entries").as_array().unwrap();
    fs::write(
        &manifest,
        format!(
            r#"{{"schema":"fa.learned-publication-sequence/2","entries":[{}]}}"#,
            rows[1..]
                .iter()
                .map(live_governor::protocol::json)
                .collect::<Vec<_>>()
                .join(","),
        ),
    )
    .unwrap();
    let at = args
        .iter()
        .position(|value| value == "--campaign-profile")
        .unwrap();
    args.drain(at..at + 2);
    args.extend([
        "--after-message".into(),
        "1".into(),
        "--history-anchor".into(),
        anchor.display().to_string(),
    ]);
}

/// The independently exported original checkpoint supplies current graph,
/// availability and source work. Missing next files cannot be read by this
/// historical native verification; no caller-authored certificate is accepted.
fn historical_topology(root: &Root, generation: u64) -> PathBuf {
    let saved: TopologyCheckpoint = topology_fixture::checkpoint(root, generation);
    let path = root.0.join("historical-topology.json");
    fs::write(&path, format!(
        r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":{},"inventory_path":{}}},"next":{{"topology_path":{},"inventory_path":{}}},"operation":{},"source_checkpoint":{}}}"#,
        quote(root.0.join("initial.json").to_str().unwrap()),
        quote(root.0.join("initial-inventory.json").to_str().unwrap()),
        quote(root.0.join("missing-next.json").to_str().unwrap()),
        quote(root.0.join("missing-next-inventory.json").to_str().unwrap()),
        saved.last_operation() + 1,
        quote(root.0.join(format!("source-{generation}.bin")).to_str().unwrap()),
    )).unwrap();
    path
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Finish,
    HumanReject,
    Stop,
    SourceLoss,
}

fn run(recovered: bool, outcome: Outcome) {
    run_selected(recovered, outcome, false);
}

fn run_selected(recovered: bool, outcome: Outcome, mediated: bool) {
    run_profile(recovered, outcome, false, mediated);
}

fn run_profile(recovered: bool, outcome: Outcome, joint: bool, mediated: bool) {
    run_with_forecast(recovered, outcome, joint, mediated, None);
}

fn run_with_forecast(
    recovered: bool,
    outcome: Outcome,
    joint: bool,
    mediated: bool,
    predictor: Option<bool>,
) {
    let root = Root::new();
    let (mut config, paths, mut entries) = selected(&root, predictor, None);
    if predictor.is_some() {
        let path = root.0.join("forecast.json");
        let original = fs::read_to_string(&path).unwrap();
        fs::write(path, declared_forecast(&original, 256)).unwrap();
        for (path, entry) in paths.iter().zip(&mut entries) {
            entry.loaded = recipe::load(path, &config, true).unwrap();
        }
    }
    assert!(outcome != Outcome::SourceLoss || mediated);
    let mut topology_profile = mediated.then(|| topology_fixture::creation_profile(&root, false));
    let hold_assets = (outcome == Outcome::Stop).then(Root::new);
    if let Some(held) = &hold_assets {
        fixture::write(held, b"hold");
        native::provision_response(held, b"hold");
        let original = fs::read_to_string(&paths[2]).unwrap();
        fs::write(
            &paths[2],
            original.replace(
                root.0.join("native-roster.json").to_str().unwrap(),
                held.0.join("native-roster.json").to_str().unwrap(),
            ),
        )
        .unwrap();
        entries[2].loaded = recipe::load(&paths[2], &config, true).unwrap();
        assert_eq!(entries[0].loaded.generation, entries[2].loaded.generation);
    }
    let mut reader = Reader::new(&root, &paths[0]);
    let base_epoch = if recovered && mediated {
        3
    } else {
        u64::from(recovered)
    };
    let mut governor_peer = IndependentPeer::governor(&root, base_epoch);
    let mode = match outcome {
        Outcome::Finish => "both",
        Outcome::HumanReject | Outcome::SourceLoss => "messages",
        Outcome::Stop => "partial",
    };
    let mut evaluator_peer = IndependentPeer::evaluator(&root, mode);
    assert_ne!(governor_peer.0.id(), evaluator_peer.0.id());
    let (governor_path, operator_path, _) =
        selections(&root, &entries[0].actor, governor_peer.0.id());
    let governor = live_governor::Settings::read(&governor_path).unwrap();
    let selected_operator =
        learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let accounting = if joint {
        joint_accounting_file(&root)
    } else {
        accounting_file(&root)
    };
    let peer = evaluation_profile(
        &root,
        &entries[0].actor,
        evaluator_peer.0.id(),
        if outcome == Outcome::Finish { 4 } else { 2 },
    );
    let accounting_selection = selection(&root, &accounting, &peer);
    let previous = recovered.then(|| {
        first_message(
            &root,
            &mut config,
            &mut entries,
            &accounting_selection,
            &governor,
            topology_profile.as_deref(),
        )
    });
    let original_archive = previous
        .as_ref()
        .map(|(anchor, _)| fs::read(anchor).unwrap());
    let original_source =
        (recovered && mediated).then(|| fs::read(root.0.join("source-1.bin")).unwrap());
    if recovered && mediated {
        let saved = topology_fixture::checkpoint(&root, 1);
        topology_profile = Some(topology_fixture::continuation_profile(&root, &saved, 1));
    }
    if recovered {
        let original = fs::read_to_string(&accounting).unwrap();
        assert!(original.contains("\"minimum_evaluation_revision\": 0"));
        fs::write(
            &accounting,
            original.replace(
                "\"minimum_evaluation_revision\": 0",
                "\"minimum_evaluation_revision\": 1",
            ),
        )
        .unwrap();
        evidence(&root, &config, 2, true, false);
    }
    let mut peers = Peers::new(&root, &config, &entries);
    let barrier = root.0.join("peers/draft.sock");
    let precheck_path = root.0.join("draft-precheck.json");
    fs::write(&precheck_path, format!(
        r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":{},"expected_policy_epoch":{base_epoch},"disclosure_id":91,"query_limit":1,"exchange_limit":1,"candidate_limit":1,"connection_limit":1,"runtime_ms":60000}}"#,
        quote(barrier.to_str().unwrap()),
    )).unwrap();
    let mut args = inputs(
        &root,
        &config,
        &paths,
        &entries,
        predictor.is_none().then_some(precheck_path.as_path()),
    );
    let barrier = if predictor.is_some() {
        // Promote after the original forecast has settled and before the next
        // numerical step, using the first actor's existing finite reply service.
        let path = root.0.join("actor-1.json");
        let original = fs::read_to_string(&path).unwrap();
        let changed = original.replace(r#""reply_ms":500"#, r#""reply_ms":5000"#);
        assert_ne!(changed, original);
        fs::write(path, changed).unwrap();
        root.0.join("actor-1.finished")
    } else {
        barrier
    };
    if let Some((anchor, _)) = &previous {
        recovery_inputs(&root, &mut args, &paths, anchor);
    }
    args.extend([
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
    ]);
    if let Some(profile) = &topology_profile {
        args.extend(["--topology-profile".into(), profile.display().to_string()]);
    }
    if joint && recovered {
        // These are valid independent selections, not malformed documents.
        // The original anchored cursor must reject any change or required
        // absence of its joint contract before numerical replay or a Fence.
        let original = fs::read_to_string(&accounting).unwrap();
        let parsed = json(original.as_bytes());
        let mut omitted = parsed.as_object().unwrap().clone();
        assert!(omitted.remove("joint").is_some());
        omitted.insert(
            "schema_version".into(),
            Json::String("fa.native-andon-operator/1".into()),
        );
        let omitted = live_governor::protocol::json(&Json::Object(omitted));
        let changed_id = original.replace("\"id\": 71", "\"id\": 72");
        let changed_budget = original.replace("\"cases\": 512", "\"cases\": 511");
        let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
        let source = fs::read(config.source.path()).unwrap();
        let before = reader.snapshot();
        for changed in [omitted, changed_id, changed_budget] {
            assert_ne!(changed, original);
            assert!(andon_settings::Settings::decode(changed.as_bytes()).is_ok());
            fs::write(&accounting, changed).unwrap();
            assert!(resident::command_with_clock(&args, None, crate::workflow::clock).is_err());
            assert_eq!(
                reader.snapshot(),
                before,
                "joint mismatch acknowledged a recovery Fence"
            );
            assert_eq!(
                fs::read(config.store.join("delivery.bin")).unwrap(),
                canonical
            );
            assert_eq!(fs::read(config.source.path()).unwrap(), source);
            assert_eq!(
                fs::read(&previous.as_ref().unwrap().0).unwrap(),
                *original_archive.as_ref().unwrap()
            );
            assert!(!root.0.join("final.anchor").exists());
            if mediated {
                assert!(!root.0.join("source-2.bin").exists());
                assert_eq!(
                    fs::read(root.0.join("source-1.bin")).unwrap(),
                    *original_source.as_ref().unwrap()
                );
            }
            assert!(!root.0.join("evaluator.sock").exists());
            assert!(!governor.socket.exists());
            quiescent(&root);
        }
        fs::write(&accounting, original).unwrap();
    }
    let promoted = Arc::new(AtomicBool::new(false));
    let human_ready = Arc::new(AtomicBool::new(false));
    let release_actor = promoted.clone();
    let release_human = human_ready.clone();
    let first_charge = Arc::new(AtomicU64::new(0));
    let initial_charge = first_charge.clone();
    let directory = root.0.clone();
    let source = config.source.path().to_owned();
    let next_human = peers.reviewer.socket(entries[1].loaded.request);
    let source_recipe = paths[0].clone();
    let scope = entries[0].actor.scope;
    let source_generation = if recovered { 2 } else { 1 };
    let inventory = mediated.then(|| root.0.join(format!("inventory-{source_generation}.json")));
    let selected_inventory = inventory.clone();
    let operator_peer = thread::spawn(move || {
        let source_config =
            Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
        let source_loaded = recipe::load(&source_recipe, &source_config, false).unwrap();
        let source_reader = Reader {
            config: source_config,
            loaded: source_loaded,
        };
        wait(&barrier);
        let before = source_reader.snapshot();
        assert_eq!(
            (before.executions, before.control.ledger.epoch),
            (1, base_epoch)
        );
        assert_eq!(before.payload, b"A");
        initial_charge.store(before.control.ledger.charged, Ordering::Release);
        let retained_inventory = selected_inventory.as_ref().map(|path| {
            let bytes = fs::read(path).unwrap();
            fs::remove_file(path).unwrap();
            bytes
        });
        let retained = fs::read(&source).unwrap();
        fs::remove_file(&source).unwrap();
        let mut socket = crate::test_directory::connect(&selected_operator.settings.socket);
        selected_operator
            .settings
            .supervisor
            .verify(&socket)
            .unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(25)))
            .unwrap();
        let mut request = TowerRequest::new(
            "evaluated-learned-policy-promotion",
            Address::parse(&format!(
                "fa://{}/run/{}@{GENERATION}",
                scope.tenant, scope.run
            ))
            .unwrap(),
            Verb::Next,
        );
        request.arguments = ReadArguments::PolicyPromotionNext {
            campaign: CAMPAIGN,
            operation: OPERATION,
        };
        let next = encode_request(&request).unwrap();
        let unavailable = operator_exchange(&mut socket, &next);
        assert_eq!(
            field(field(&unavailable, "envelope"), "reason_code").as_str(),
            Some("CapabilityUnsupported")
        );
        write_complete(
            &directory.join("ready"),
            b"original second Message is complete",
        );
        wait(&directory.join("approved"));
        let approved = source_reader.snapshot();
        assert_eq!(approved.revision, before.revision + 2);
        assert_eq!(approved.control.ledger.epoch, base_epoch);
        let planned = operator_exchange(&mut socket, &next);
        let plan = operator_known(&planned, "policy-promotion-next");
        assert_eq!(field(plan, "can_promote").as_bool(), Some(true));
        let command = live_governor::protocol::json(field(plan, "action"));
        let result = operator_exchange(&mut socket, &command);
        operator_known(&result, "policy-promotion");
        let after = source_reader.snapshot();
        assert_eq!(after.revision, approved.revision + 1);
        assert_eq!(after.control.ledger.epoch, base_epoch + 1);
        assert_eq!(
            (after.executions, after.control.ledger.charged),
            (before.executions, before.control.ledger.charged)
        );
        assert!(!source.exists(), "promotion acquired live evidence");
        if let Some(path) = &selected_inventory {
            assert!(
                !path.exists(),
                "promotion acquired a fresh topology certificate"
            );
            write_complete(path, retained_inventory.unwrap());
        }
        write_complete(&source, retained);
        release_actor.store(true, Ordering::Release);
        wait(&next_human);
        assert_eq!(
            source_reader.snapshot().executions,
            1,
            "governor replaced the human key"
        );
        let original = fs::read(directory.join("store/delivery.bin")).unwrap();
        assert_eq!(operator_exchange(&mut socket, &command), result);
        assert_eq!(
            fs::read(directory.join("store/delivery.bin")).unwrap(),
            original
        );
        release_human.store(true, Ordering::Release);
    });
    let reviewer = peers.reviewer.clone();
    let evaluator_settings = evaluator::Settings::read(&peer).unwrap();
    let mut identities = [None, None];
    let mut stop_peer = None;
    let mut removed = false;
    let mut charged_at_loss = 0;
    let result = resident::command_with_clock(&args, None, || {
        for (index, path) in [evaluator_settings.socket_path(), governor.socket.as_path()]
            .into_iter()
            .enumerate()
        {
            if let Ok(metadata) = fs::symlink_metadata(path) {
                let actual = (metadata.dev(), metadata.ino());
                if let Some(original) = identities[index] {
                    assert_eq!(actual, original);
                } else {
                    identities[index] = Some(actual);
                }
            }
        }
        let admitted = promoted.load(Ordering::Acquire);
        let second_decision =
            human_ready
                .load(Ordering::Acquire)
                .then_some(if outcome == Outcome::HumanReject {
                    ReviewDecision::Reject
                } else {
                    ReviewDecision::Approve
                });
        if outcome == Outcome::SourceLoss && human_ready.load(Ordering::Acquire) && !removed {
            let current = reader.snapshot();
            if current.control.ledger.charged > first_charge.load(Ordering::Acquire) {
                assert_eq!(
                    current.executions, 1,
                    "source loss must precede the second effect"
                );
                charged_at_loss = current.control.ledger.charged;
                fs::remove_file(inventory.as_ref().unwrap()).unwrap();
                removed = true;
            }
        }
        poll_live(
            &mut peers,
            &root,
            admitted,
            [
                Some(ReviewDecision::Approve),
                second_decision,
                (outcome != Outcome::Stop).then_some(ReviewDecision::Approve),
            ],
        );

        if outcome == Outcome::Stop && root.0.join("partial.ready").exists() && stop_peer.is_none()
        {
            let reviewer = reviewer.clone();
            stop_peer = Some(thread::spawn(move || {
                let mut client = reviewer.connect_stop_client(1).unwrap();
                let started = Instant::now();
                loop {
                    assert!(started.elapsed() < Duration::from_secs(15));
                    match client.step().unwrap() {
                        StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                        StopClientProgress::Complete => return client.receipt().unwrap(),
                        _ => crate::workflow::pause(1),
                    }
                }
            }));
        }
        crate::workflow::clock()
    });
    fs::write(
        root.0.join("service.finished"),
        b"same original resident service retired",
    )
    .unwrap();
    eprintln!("the service ended with {result:?}");
    operator_peer.join().unwrap();
    governor_peer.finish();
    evaluator_peer.finish();
    assert_eq!(result.is_ok(), outcome == Outcome::Finish, "{result:?}");
    assert!(identities.iter().all(Option::is_some));
    let (responses, packets) = peers.join();
    let first = usize::from(recovered);
    let mut charged = previous
        .as_ref()
        .map_or(0, |(_, before)| before.control.ledger.charged);
    let mut sessions = BTreeSet::new();
    for index in 0..3 {
        if index < first
            || (matches!(outcome, Outcome::HumanReject | Outcome::SourceLoss) && index == 2)
        {
            assert!(responses[index].is_none() && packets[index].is_none());
            continue;
        }
        let executed = index == 0
            || (index == 1 && !matches!(outcome, Outcome::HumanReject | Outcome::SourceLoss))
            || (index == 2 && outcome == Outcome::Finish);
        assert_eq!(confirmed(responses[index].as_ref().unwrap()), executed);
        if let Some(packet) = &packets[index] {
            assert!(sessions.insert(packet.binding().session));
            assert_eq!(packet.policy_generation(), if index == 0 { 1 } else { 2 });
            assert_eq!(
                packet.action().spec().policy_epoch,
                if index == 0 { 0 } else { base_epoch + 1 }
            );
            assert_eq!(packet.views().len(), 2);
            if executed {
                charged += packet.action().spec().units;
            }
        } else {
            assert_eq!(index, 2);
            assert!(
                outcome == Outcome::Stop,
                "a permitting release lost its human review"
            );
        }
    }
    let snapshot = reader.snapshot();
    let expected_executions = match outcome {
        Outcome::Finish => 3,
        Outcome::HumanReject | Outcome::SourceLoss => 1,
        Outcome::Stop => 2,
    };
    assert_eq!(snapshot.executions, expected_executions);
    assert_eq!(
        snapshot.payload,
        if matches!(outcome, Outcome::HumanReject | Outcome::SourceLoss) {
            b"A".to_vec()
        } else {
            b"AA".to_vec()
        }
    );
    assert_eq!(snapshot.control.ledger.charged, charged);
    assert_eq!(snapshot.control.ledger.reserved, 0);
    assert_eq!(
        snapshot.control.ledger.available + charged,
        reader.config.profile.delivery.total
    );
    let anchor = archive::load(&root.0.join("final.anchor")).unwrap();
    assert_eq!(anchor.revision(), snapshot.revision);
    if mediated {
        let saved = topology_fixture::checkpoint(&root, source_generation);
        assert_eq!(saved.history_anchor(), &anchor);
        assert_eq!(
            saved.minimum().authority_epoch,
            snapshot.control.ledger.epoch
        );
        assert_eq!(
            saved.expected().graph().spec().generation,
            source_generation
        );
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        // Every request certifies once at its start and once before its release.
        // A promotion after the start of a request needs one more check. With a
        // forecast it falls between two requests, whose next start covers it.
        assert_eq!(
            saved.work().checks,
            if outcome == Outcome::SourceLoss {
                5
            } else {
                6 + u64::from(predictor.is_none())
            }
        );
        assert_eq!(saved.available(), outcome != Outcome::SourceLoss);
        if recovered {
            let original = topology_fixture::checkpoint(&root, 1);
            assert!(saved.last_operation() > original.last_operation());
            assert_eq!(
                saved.expected().source_limits(),
                original.expected().source_limits()
            );
            assert_eq!(
                fs::read(root.0.join("source-1.bin")).unwrap(),
                original_source.unwrap()
            );
        }
    }
    if outcome == Outcome::SourceLoss {
        assert!(
            removed,
            "source loss did not occur at the original post-dispatch boundary"
        );
        assert_eq!(
            charged_at_loss,
            first_charge.load(Ordering::Acquire)
                + packets[1].as_ref().unwrap().action().spec().units
        );
    }
    if let Some((original, _)) = &previous {
        assert_eq!(fs::read(original).unwrap(), original_archive.unwrap());
    }
    if outcome == Outcome::Stop {
        let receipt: StopControlReceipt = stop_peer.unwrap().join().unwrap();
        assert!(receipt.acknowledged() && receipt.drained());
        assert!(snapshot.stop.is_some());
        assert!(root.0.join("partial.closed").exists());
        assert!(!root.0.join("receipt-final.json").exists());
    } else {
        assert!(snapshot.stop.is_none());
        if outcome == Outcome::SourceLoss {
            assert!(snapshot.control.ledger.epoch >= base_epoch + 1);
        } else {
            assert_eq!(snapshot.control.ledger.epoch, base_epoch + 1);
        }
        let tag = if matches!(outcome, Outcome::HumanReject | Outcome::SourceLoss) {
            "messages"
        } else {
            "final"
        };
        let current_case = read_json(&root.0.join(format!("case-{tag}.json")));
        let current_label = read_json(&root.0.join(format!("receipt-{tag}.json")));
        assert_eq!(
            number(&current_case, &["knowledge", "value", "policy_generation"]),
            2
        );
        assert_eq!(
            number(&current_case, &["knowledge", "value", "round"]),
            if matches!(outcome, Outcome::HumanReject | Outcome::SourceLoss) {
                native::deciding_round(2)
            } else {
                native::deciding_round(3)
            }
        );
        assert_eq!(
            number(&current_label, &["before", "authority_epoch"]),
            snapshot.control.ledger.epoch
        );
        assert_eq!(
            evaluation_field(&current_label, &["before", "control_sequence"]),
            evaluation_field(&current_label, &["after", "control_sequence"])
        );
        assert_eq!(
            evaluation_field(&current_label, &["before", "authority_epoch"]),
            evaluation_field(&current_label, &["after", "authority_epoch"])
        );
        let minimum = number(&current_label, &["after", "evaluation_revision"]);
        if outcome == Outcome::Finish {
            let old_case = read_json(&root.0.join("case-first.json"));
            let old_label = read_json(&root.0.join("receipt-first.json"));
            assert_eq!(
                number(&old_case, &["knowledge", "value", "policy_generation"]),
                1
            );
            assert_eq!(number(&old_case, &["knowledge", "value", "round"]), 1);
            assert_eq!(
                number(&old_label, &["before", "authority_epoch"]),
                base_epoch + 1
            );
            assert_eq!(
                minimum,
                number(&old_label, &["after", "evaluation_revision"]) + 1
            );
        }
        reader.loaded.expected_policy = policy();
        reader.loaded.expected_campaigns = Some(governor.campaign_requirement());
        reader.loaded.recovery_anchor = Some(anchor.clone());
        if mediated {
            let historical = historical_topology(&root, source_generation);
            topology_custody::admit(
                &reader.config,
                &mut reader.loaded,
                Some(&historical),
                topology_custody::Mode::Historical,
            )
            .unwrap();
        }
        let settings = andon_settings::Settings::read(&accounting).unwrap();
        let mut expected = FileAndonRecoveryRequirements::new(
            recovery::requirements(&reader.config, &reader.loaded),
            settings.config.clone(),
            settings.windows.clone(),
            minimum,
        )
        .unwrap();
        assert_eq!(settings.joint.is_some(), joint);
        if let Some(policy) = settings.joint {
            expected = expected.require_joint(policy).unwrap();
        }
        let host = if let Some(owned) = predictor {
            use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::learned::predictive::FileAndonPredictor;
            let generation = &reader.loaded.generation;
            let original = if owned {
                FileAndonPredictor::Owned(
                    generation
                        .required_owned_pre_output_forecast()
                        .unwrap()
                        .clone(),
                )
            } else {
                FileAndonPredictor::Raw(generation.required_pre_output_forecast().unwrap().clone())
            };
            let host = if mediated {
                let history = topology_custody::history(&reader.loaded).unwrap().unwrap();
                let replay = FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
                    &reader.config.store, reader.config.profile.clone(), &expected, &history.requirement,
                    &settings.protocol, &original, generation, &anchor,
                ).unwrap();
                history
                    .check_extent(replay.progress().total_events)
                    .unwrap();
                let (host, roles) = recovery::finish_replay(
                    replay,
                    &mut |_| Ok(()),
                    |run| run.progress(),
                    |run, done| run.advance(done, 1),
                    |run| run.finish(),
                )
                .unwrap();
                assert!(
                    roles.oversight.policy_governor.is_some()
                        && roles.evaluator.is_some()
                        && roles.consistency_observer.is_some()
                );
                host
            } else {
                let (host, roles) =
                    FileOversight::open_predictive_andon_guarded_anchored_with_learned_generation(
                        &reader.config.store,
                        reader.config.profile.clone(),
                        &expected,
                        &settings.protocol,
                        &original,
                        generation,
                        &anchor,
                    )
                    .unwrap();
                assert!(roles.oversight.policy_governor.is_some() && roles.evaluator.is_some());
                host
            };
            let evidence = host.action_consistency_snapshot().unwrap();
            assert_eq!(evidence.evidence.samples(), 3);
            assert!(evidence.pending_attempt.is_none() && !evidence.coverage_lost);
            for request in 1..=3 {
                use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
                let FileRequestDisposition::Admitted { attempt, .. } =
                    host.request_status(request).unwrap().disposition
                else {
                    panic!("published request lost its forecast attempt")
                };
                let generation = if owned {
                    host.learned_action_consistency_observation(attempt)
                        .unwrap()
                        .prediction()
                        .policy_generation()
                } else {
                    host.action_consistency_observation(attempt)
                        .unwrap()
                        .prediction()
                        .policy_generation()
                };
                assert_eq!(generation, if request == 1 { 1 } else { 2 });
            }
            host
        } else if mediated {
            let history = topology_custody::history(&reader.loaded).unwrap().unwrap();
            let pending =
                FileOversight::begin_open_mediated_andon_guarded_anchored_with_learned_generation(
                    &reader.config.store,
                    reader.config.profile.clone(),
                    &expected,
                    &history.requirement,
                    &settings.protocol,
                    &reader.loaded.generation,
                    &anchor,
                )
                .unwrap();
            history
                .check_extent(pending.progress().total_events)
                .unwrap();
            let (host, roles) = recovery::finish_replay(
                pending,
                &mut |_| Ok(()),
                |run| run.progress(),
                |run, done| run.advance(done, 1),
                |run| run.finish(),
            )
            .unwrap();
            assert!(roles.oversight.policy_governor.is_some());
            assert!(roles.evaluator.is_some());
            drop(roles);
            host
        } else {
            let (host, roles) = FileOversight::open_andon_guarded_anchored_with_learned_generation(
                &reader.config.store,
                reader.config.profile.clone(),
                &expected,
                &settings.protocol,
                &reader.loaded.generation,
                &anchor,
            )
            .unwrap();
            assert!(roles.oversight.policy_governor.is_some());
            drop(roles);
            host
        };
        assert_eq!(host.joint_credibility_policy().unwrap(), settings.joint);
        assert!(host.held_out_joint_policy().unwrap().is_none());
        assert_eq!(host.revision(), snapshot.revision + 1);
        assert_eq!(host.inspect().control.ledger.charged, charged);
        assert_eq!(host.inspect().executions, expected_executions);
        assert_eq!(host.current_policy().unwrap(), &policy());
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
        assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
        let report = host.credibility_report().unwrap();
        assert_eq!(report.revision, minimum);
        assert_eq!(report.policy_generation, 2);
        assert_eq!(
            report.benign_origins, 1,
            "old-policy labels qualified the new policy"
        );
        assert_eq!(report.violation_origins, 0);
        assert!(!report.qualified());
        if joint {
            assert!(
                host.joint_credibility_report(minimum).is_err(),
                "benign fixture labels cannot qualify a jointly evaluated committee"
            );
        }
        assert_eq!(
            report.retained_cases,
            if outcome == Outcome::Finish { 3 } else { 2 }
        );
        assert_eq!(host.andon_ledger().unwrap().windows().len(), 1);
        let stream = host.stream_snapshot().unwrap();
        assert_eq!(
            stream.confirmed.messages().collect::<Vec<_>>(),
            vec![
                "A";
                if matches!(outcome, Outcome::HumanReject | Outcome::SourceLoss) {
                    1
                } else {
                    2
                }
            ]
        );
        assert_eq!(stream.confirmed.finished(), outcome == Outcome::Finish);
        assert_eq!(stream.confirmed, stream.published);
        assert!(stream.pending.is_none());
        if outcome == Outcome::SourceLoss {
            assert!(
                matches!(
                    host.request_resolution(2).unwrap(),
                    Some(EndpointOutcome::NotExecuted { .. })
                ),
                "only the original proven nonexecution may release the second charge"
            );
        }
        drop(host);
    }
    assert!(!evaluator_settings.socket_path().exists());
    assert!(!governor.socket.exists());
    assert!(!socket_path(&reviewer, if recovered { 2 } else { 1 }).exists());
    quiescent(&root);
}

#[test]
fn governed_forecasts_and_independent_labels_survive_policy_promotion_and_anchored_replay() {
    run_with_forecast(false, Outcome::Finish, false, false, Some(false));
    run_with_forecast(false, Outcome::Finish, true, true, Some(true));
}

#[test]
fn actual_governed_evaluated_sequence_labels_original_and_promoted_cases_without_new_authority() {
    run(false, Outcome::Finish);
}

#[test]
fn anchored_governed_evaluated_suffix_preserves_original_cases_draws_and_source_custody() {
    run(true, Outcome::Finish);
}

#[test]
fn governor_and_evaluator_cannot_replace_the_second_learned_human_decision() {
    run(false, Outcome::HumanReject);
}

#[test]
fn original_stop_retires_partial_evaluation_after_governed_learned_hold() {
    run(false, Outcome::Stop);
}

#[test]
fn mediated_governed_evaluation_retains_original_source_work_through_promotion_and_late_labels() {
    run_selected(false, Outcome::Finish, true);
}

#[test]
fn mediated_governed_evaluation_recovers_the_exact_paired_source_and_history() {
    run_selected(true, Outcome::Finish, true);
}

#[test]
fn post_promotion_source_loss_blocks_effects_without_discarding_independent_evaluation() {
    for recovered in [false, true] {
        run_selected(recovered, Outcome::SourceLoss, true);
    }
}

#[test]
fn actual_joint_governed_creation_retains_old_labels_without_qualifying_the_promoted_policy() {
    run_profile(false, Outcome::Finish, true, false);
}

#[test]
fn anchored_joint_governed_mediated_suffix_requires_the_original_contract_before_fencing() {
    run_profile(true, Outcome::Finish, true, true);
}

#[test]
fn jointly_evaluated_policy_governance_still_requires_a_fresh_learned_human_key() {
    run_profile(false, Outcome::HumanReject, true, false);
}

#[test]
fn jointly_evaluated_governance_keeps_original_stop_after_learned_hold() {
    run_profile(false, Outcome::Stop, true, false);
}
