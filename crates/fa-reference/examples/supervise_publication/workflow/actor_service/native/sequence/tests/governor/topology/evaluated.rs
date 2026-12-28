//! Actual independent labels, policy promotion and topology share one native
//! owner. A label cannot replace either the current graph or the human key.
use super::super::super::andon_tests::EvaluatorProcess;
use super::*;
use crate::workflow::actor_service::{andon_settings, native::evaluation as native_evaluation};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    FileGuardSet, FileRecoveryRequirements, evaluation::andon::FileAndonRecoveryRequirements,
    mediated::FileTopologyRequirement,
};
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;
use std::{os::unix::fs::MetadataExt, sync::atomic::AtomicU64};

fn evaluation(
    root: &Root,
    config: &Config,
    custody: &mut mediated::Selection,
    peer: &EvaluatorProcess,
    joint: bool,
) -> andon_settings::Settings {
    let bytes: &[u8] = if joint {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/joint_native_andon_operator.json"
        ))
    } else {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json"
        ))
    };
    let settings = root.0.join("andon.json");
    fs::write(&settings, bytes).unwrap();
    custody
        .select_evaluation(
            config,
            native_evaluation::Options::live(
                settings,
                peer.selected.socket_path().with_file_name("evaluator.json"),
                None,
            ),
        )
        .unwrap();
    andon_settings::Settings::decode(bytes).unwrap()
}

fn label(peer: &mut EvaluatorProcess, request: u64) {
    let (accepted, receipt) = peer.operation("label", request);
    assert!(accepted, "{}", String::from_utf8_lossy(&receipt));
    assert_eq!(field(&json(&receipt), "status").as_str(), Some("applied"));
}

#[test]
fn native_topology_governance_retains_its_evaluator_through_promotion_and_finish() {
    for joint in [false, true] {
        promoted_with_evaluation(joint, false);
    }
}

#[test]
fn independent_labels_and_policy_promotion_cannot_replace_current_native_topology() {
    promoted_with_evaluation(true, true);
}

fn promoted_with_evaluation(joint: bool, withdraw_graph: bool) {
    let root = Root::new();
    let (mut config, entries, reviewer) = selected(&root, true);
    config.profile.delivery.total = 4096;
    config.programs = helper_programs(&root);
    let reader = Reader::new(&config, &entries[0]);
    let mut governor_peer = GovernorChild::start(&root);
    let mut custody = governance(
        &root,
        &config,
        &entries[0].actor,
        Mode::Create,
        governor_peer.0.id(),
        None,
    );
    let governor = live_governor::Settings::read(&root.0.join("governor.json")).unwrap();
    let peer_root = Root::new();
    let mut evaluator_peer = EvaluatorProcess::start(&peer_root, &entries[0].actor, 4);
    let evaluator = evaluator_peer.selected.clone();
    assert_ne!(evaluator.evaluator.pid, Some(governor_peer.0.id()));
    let accounting = evaluation(&root, &config, &mut custody, &evaluator_peer, joint);
    let initial_graph = LoadedAuthorityTopology::from_json_bytes(
        &fs::read(root.0.join("graph-1.json")).unwrap(),
        &fs::read(root.0.join("inventory-1.json")).unwrap(),
    )
    .unwrap()
    .graph()
    .clone();
    let source_policy = config.source_policy;
    let operator = live_operator::Settings::read(&root.0.join("operator.json")).unwrap();
    let mut output = DraftOutput {
        inner: GovernedOutput::new(&entries),
        ready: root.0.join("original-draft"),
    };
    let released = output.inner.released.clone();
    let refreshed = output.inner.refreshed.clone();
    let ready = output.ready.clone();
    let profiles = output.inner.profiles.clone();
    let mut humans = Humans::new(
        &reviewer,
        &reader,
        [
            Some(ReviewDecision::Approve),
            None,
            Some(ReviewDecision::Approve),
        ],
    );
    let human_ready = Arc::new(AtomicBool::new(false));
    let release_human = human_ready.clone();
    let evaluator_inode = Arc::new(AtomicU64::new(0));
    let original_evaluator_inode = evaluator_inode.clone();
    let directory = root.0.clone();
    let store = config.store.clone();
    let host_profile = config.profile.clone();
    let source = config.source.path().to_path_buf();
    let human_socket = reviewer.socket(REQUESTS[1]);
    let scope = entries[0].actor.scope;
    let peer = thread::spawn(move || {
        let inspect = || FileOversight::read_publication(&store, &host_profile).unwrap();
        wait(&ready);
        let before = inspect();
        assert_eq!(before.executions, 1);
        assert_eq!(before.payload, b"A");
        assert!(evaluator_peer.selected.socket_path().exists());
        assert_ne!(original_evaluator_inode.load(Ordering::Acquire), 0);
        assert_eq!(
            fs::metadata(evaluator_peer.selected.socket_path())
                .unwrap()
                .ino(),
            original_evaluator_inode.load(Ordering::Acquire)
        );
        fs::remove_file(&source).unwrap();
        let mut socket = operator_tests::connect(&operator);
        write_complete(
            &directory.join("ready"),
            b"independent campaign may inspect",
        );
        wait(&directory.join("approved"));
        let approved = inspect();
        assert_eq!(approved.revision, before.revision + 2);
        assert_eq!(approved.control.ledger.epoch, 0);
        let mut request = TowerRequest::new(
            "evaluated-topology-native-promotion",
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
        let plan = operator_exchange(&mut socket, &encode_request(&request).unwrap());
        let plan = operator_known(&plan, "policy-promotion-next");
        assert_eq!(field(plan, "can_promote").as_bool(), Some(true));
        let command = live_governor::protocol::json(field(plan, "action"));
        let promoted = operator_exchange(&mut socket, &command);
        assert_promotion_cut(&promoted, &approved);
        let after = inspect();
        assert_eq!(after.control.ledger.epoch, 1);
        assert_eq!(
            (after.executions, after.control.ledger.charged),
            (before.executions, before.control.ledger.charged)
        );
        assert!(
            !source.exists(),
            "promotion must not refresh actor evidence"
        );

        // This is the original evaluator's recorded old-policy case. Its
        // acknowledged assessment cannot invent current source or an effect.
        label(&mut evaluator_peer, REQUESTS[0]);
        assert!(!source.exists());
        assert_eq!(inspect().executions, 1);
        let started = Instant::now();
        while !refreshed.load(Ordering::Acquire) {
            assert!(started.elapsed() < Duration::from_secs(25));
            pause(1);
        }
        write_complete(&source, current_evidence(scope));
        released.store(true, Ordering::Release);
        wait(&human_socket);
        assert_eq!(inspect().executions, 1);
        assert_eq!(
            fs::metadata(evaluator_peer.selected.socket_path())
                .unwrap()
                .ino(),
            original_evaluator_inode.load(Ordering::Acquire),
            "promotion must retain the original evaluator listener and finite candidate budget"
        );
        label(&mut evaluator_peer, REQUESTS[1]);
        assert_eq!(
            inspect().executions,
            1,
            "policy approval and an independent label are not the next human key"
        );
        evaluator_peer.finish();
        let canonical = fs::read(store.join("delivery.bin")).unwrap();
        assert_eq!(operator_exchange(&mut socket, &command), promoted);
        assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
        if withdraw_graph {
            fs::remove_file(directory.join("graph-1.json")).unwrap();
        }
        release_human.store(true, Ordering::Release);
    });
    let result = mediated::run(
        config,
        entries,
        &reviewer,
        None,
        Mode::Create,
        &custody,
        || {
            if reviewer.socket(REQUESTS[0]).exists() && evaluator_inode.load(Ordering::Acquire) == 0
            {
                evaluator_inode.store(
                    fs::metadata(evaluator.socket_path()).unwrap().ino(),
                    Ordering::Release,
                );
            }
            if human_ready.load(Ordering::Acquire) {
                humans.decisions[1] = Some(ReviewDecision::Approve);
            }
            humans.poll();
            crate::workflow::clock()
        },
        &mut output,
    );
    peer.join().unwrap();
    governor_peer.finish();
    let source = mediation::checkpoint(&root, 1);
    assert!(source.work().checks >= 5);
    let packets = humans.join();
    let references = output
        .inner
        .documents
        .iter()
        .filter_map(|document| match decode_command(document).unwrap() {
            Command::Submit { request, proposal } if request == REQUESTS[1] => Some(proposal),
            _ => None,
        })
        .collect::<Vec<_>>();
    let old = references
        .iter()
        .find(|proposal| proposal.expected_policy_epoch == 0)
        .unwrap();
    let fresh = references
        .iter()
        .find(|proposal| proposal.expected_policy_epoch == 1)
        .unwrap();
    assert_eq!(
        (&old.payload, old.target, old.units, old.deadline),
        (&fresh.payload, fresh.target, fresh.units, fresh.deadline)
    );
    let replies = output.inner.join();
    let first = packets[0].as_ref().unwrap();
    let second = packets[1].as_ref().unwrap();
    assert_ne!(first.binding().session, second.binding().session);
    assert_eq!(second.action().spec().policy_epoch, 1);
    assert_eq!(second.policy_generation(), 2);
    assert!(executed(&replies[0]));
    let stream = reader.stream();
    if withdraw_graph {
        assert!(result.is_err());
        assert_eq!(replies.len(), 2);
        assert!(!executed(&replies[1]));
        assert!(packets[2].is_none());
        assert_eq!(stream.publication.executions, 1);
        assert_eq!(stream.publication.payload, b"A");
        assert_eq!(
            stream.publication.control.ledger.charged,
            first.action().spec().units
        );
        assert!(!source.available());
        assert!(!stream.confirmed.finished());
    } else {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(replies.len(), 3);
        assert!(replies.iter().all(executed));
        assert_eq!(stream.publication.executions, 3);
        assert_eq!(stream.publication.payload, b"AA");
        assert!(stream.confirmed.finished());
        assert!(source.work().checks >= 7);
        assert_eq!(
            stream.publication.control.ledger.charged,
            packets
                .iter()
                .flatten()
                .map(|packet| packet.action().spec().units)
                .sum::<u64>()
        );
        assert_eq!(packets[2].as_ref().unwrap().policy_generation(), 2);
    }
    // The promotion raises the epoch once. Withdrawing the changed graph raises
    // it again, and so does the Stop with which the failed service ends.
    assert_eq!(stream.publication.stop.is_some(), withdraw_graph);
    assert_eq!(
        stream.publication.control.ledger.epoch,
        if withdraw_graph { 3 } else { 1 }
    );
    assert_eq!(stream.publication.control.ledger.reserved, 0);
    assert_eq!(
        stream.publication.control.ledger.available + stream.publication.control.ledger.charged,
        reader.profile.delivery.total
    );
    assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
    reader.no_generation(9);
    assert_eq!(stream.confirmed, stream.published);
    assert!(stream.pending.is_none());

    let effective_policy = crate::config::policy_from_json(json(br#"{"generation":2,"nodes":[{"op":"exact_value","key":7,"value_hex":"6f6b"},{"op":"payload_at_most","maximum":256},{"op":"units_at_most","maximum":512},{"op":"all","children":[0,1,2]}]}"#)).unwrap();
    let base = FileRecoveryRequirements {
        guards: FileGuardSet {
            stream: Some(reader.stream),
            decoder: Some(reader.decoder.clone()),
            decoder_stop: None,
            source: Some(source_policy),
            identity: None,
            campaigns: Some(governor.campaign_requirement()),
            credential: None,
            judges: Default::default(),
        },
        effective_policy,
        credential_epoch: None,
        minimum: source.minimum(),
    };
    let mut expected = FileAndonRecoveryRequirements::new(
        base,
        accounting.config.clone(),
        accounting.windows.clone(),
        0,
    )
    .unwrap();
    if let Some(joint) = accounting.joint {
        expected = expected.require_joint(joint).unwrap();
    }
    let topology = FileTopologyRequirement {
        initial: initial_graph,
        current: source.expected().graph().clone(),
        available: source.available(),
    };
    let canonical = fs::read(reader.store.join("delivery.bin")).unwrap();
    let snapshot = FileOversight::read_mediated_andon_guarded(
        &reader.store,
        &reader.profile,
        &expected,
        &topology,
        &accounting.protocol,
        source.history_anchor(),
    )
    .unwrap();
    assert_eq!(
        fs::read(reader.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(
        snapshot.credibility.report.retained_cases,
        if withdraw_graph { 2 } else { 3 }
    );
    assert_eq!(
        snapshot.credibility.report.pending_cases,
        usize::from(!withdraw_graph)
    );
    assert_eq!(snapshot.credibility.report.benign_origins, 1);
    assert_eq!(snapshot.credibility.report.policy_generation, 2);
    assert_eq!(snapshot.accounting.windows()[&1].false_stops, 0);
    assert!(!governor.socket.exists());
    assert!(!root.0.join("operator.sock").exists());
    assert!(!evaluator.socket_path().exists());
    closed(&profiles, &reviewer);
}

#[test]
fn native_topology_cannot_assign_the_governor_kernel_identity_to_its_evaluator() {
    let root = Root::new();
    let (config, entries, reviewer) = selected(&root, true);
    let profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    let peer_root = Root::new();
    let peer = EvaluatorProcess::start(&peer_root, &entries[0].actor, 2);
    let mut custody = governance(
        &root,
        &config,
        &entries[0].actor,
        Mode::Create,
        peer.selected.evaluator.pid.unwrap(),
        None,
    );
    evaluation(&root, &config, &mut custody, &peer, false);
    let source_path = config.source.path().to_path_buf();
    let source = fs::read(&source_path).unwrap();
    let store = config.store.clone();
    let mut output = Vec::new();
    let error = mediated::run(
        config,
        entries,
        &reviewer,
        None,
        Mode::Create,
        &custody,
        || panic!("overlapping governor/evaluator authority reached a clock"),
        &mut output,
    )
    .unwrap_err();
    assert!(error.contains("disjoint credential sets"), "{error}");
    assert!(output.is_empty());
    assert!(!store.exists());
    assert_eq!(fs::read(source_path).unwrap(), source);
    for path in ["governor.sock", "operator.sock", "history-1", "source-1"] {
        assert!(!root.0.join(path).exists());
    }
    assert!(!peer.selected.socket_path().exists());
    peer.finish();
    closed(&profiles, &reviewer);
}
