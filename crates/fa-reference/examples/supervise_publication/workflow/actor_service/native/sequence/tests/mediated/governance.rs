//! Independent policy approval does not replace current topology, evidence,
//! native generation or the human key for a later resident publication.
#[path = "governed_recovery.rs"]
mod recovery;

use super::super::{
    andon_tests::EvaluatorProcess,
    governor_tests::{
        CAMPAIGN, FRESH_SOURCE, GENERATION, GovernedOutput, GovernorChild, OPERATION, field,
        helper_programs, json, operator_exchange, operator_known, selections, wait, write_complete,
    },
};
use super::*;
use crate::workflow::actor_service::{
    governor as live_governor, native::evaluation as native_evaluation,
};
use fa_reference::Snapshot;
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot,
};
use fa_reference::address_resolver::Address;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, encode_request};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaterRelease {
    Approve,
    Reject,
}

fn wait_flag(flag: &AtomicBool, reason: &str) {
    let started = Instant::now();
    while !flag.load(Ordering::Acquire) {
        assert!(started.elapsed() < Duration::from_secs(25), "{reason}");
        pause(1);
    }
}

#[test]
fn topology_checked_policy_promotion_still_requires_the_next_human_key() {
    governed_sequence(LaterRelease::Reject, Some(true));
}

fn governance_paths(root: &Root, requirements: Option<PathBuf>) -> mediated::GovernancePaths {
    mediated::GovernancePaths {
        governor: root.0.join("governor.json"),
        operator: root.0.join("operator.json"),
        generation: GENERATION,
        requirements,
    }
}

fn governed_sequence(later: LaterRelease, accounting: Option<bool>) {
    let root = Root::new();
    let _ = governed_sequence_until(&root, later, accounting, true);
}

fn governed_sequence_until(
    root: &Root,
    later: LaterRelease,
    accounting: Option<bool>,
    finish: bool,
) -> (Reader, PeerProfile, Vec<Option<ReviewPacket>>) {
    let (mut config, mut entries, reviewer) = selected(root, true);
    if !finish {
        entries.truncate(2);
    }
    config.programs = helper_programs(root);
    let reader = Reader::new(&config, &entries[0]);
    let peer_store = config.store.clone();
    let peer_profile = config.profile.clone();
    let mut custody = selection(root, &config, Mode::Create, true);
    let mut governor_child = GovernorChild::start(root);
    let (governor, selected_operator) = selections(root, &entries[0].actor, governor_child.0.id());
    let governor_socket = governor.socket.clone();
    let operator_settings = selected_operator.settings.clone();
    let operator_socket = operator_settings.socket.clone();
    let evaluator_root = Root::new();
    let mut evaluator = accounting.map(|joint| {
        let peer = EvaluatorProcess::start(&evaluator_root, &entries[0].actor, 4);
        assert_ne!(peer.selected.evaluator.pid, Some(governor_child.0.id()));
        let path = root.0.join("andon.json");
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
        fs::write(&path, bytes).unwrap();
        custody
            .select_evaluation(
                &config,
                native_evaluation::Options::live(
                    path,
                    evaluator_root.0.join("evaluator.json"),
                    None,
                ),
            )
            .unwrap();
        peer
    });
    let evaluator_socket = evaluator
        .as_ref()
        .map(|peer| peer.selected.socket_path().to_owned());
    custody
        .select_governance(&config, governance_paths(root, None))
        .unwrap();
    let mut output = GovernedOutput::new(&entries);
    let ready = output.ready.clone();
    let refreshed = output.refreshed.clone();
    let release_actor = output.released.clone();
    let profiles = output.profiles.clone();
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
    let directory = root.0.clone();
    let source = config.source.path().to_owned();
    let next_human = reviewer.socket(REQUESTS[1]);
    let scope = entries[0].actor.scope;
    let fresh_source = EvidenceSnapshot::new(
        EvidenceIdentity {
            scope,
            source: 51,
            generation: 2,
        },
        Snapshot {
            semantic_epoch: 2,
            complete: true,
            values: BTreeMap::from([(7, b"ok".to_vec())]),
        },
        ["alpha", "beta"]
            .into_iter()
            .map(|member| {
                (
                    member.to_owned(),
                    format!("review this fixture: {member}; {FRESH_SOURCE}").into_bytes(),
                )
            })
            .collect(),
    )
    .unwrap()
    .encode();
    let operator_peer = thread::spawn(move || {
        let inputs = recipe::load(
            &directory.join("recipe.json"),
            peer_profile.delivery.scope.tenant,
            peer_profile.delivery.limits.bytes,
        )
        .unwrap();
        let peer_reader = Reader {
            store: peer_store,
            profile: peer_profile,
            decoder: inputs.decoder,
            tokenizer: inputs.tokenizer,
            stream: inputs.stream,
        };
        // A bound actor socket alone does not prove generation completed. The
        // emitted original reference supplies this barrier without a precheck.
        wait_flag(
            &ready,
            "the second original source reference was not emitted",
        );
        let before = peer_reader.publication();
        assert_eq!(
            (before.executions, before.payload.as_slice()),
            (1, b"A".as_slice())
        );
        assert_eq!(before.control.ledger.epoch, 0);
        let numerical = peer_reader.progress(8).numerical.numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (8, 4));
        assert_ne!(fs::read(&source).unwrap(), fresh_source);
        fs::remove_file(&source).unwrap();
        let mut socket = operator_tests::connect(&operator_settings);
        let mut request = TowerRequest::new(
            "mediated-native-promotion",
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
            b"original native Message is ready",
        );
        wait(&directory.join("approved"));
        let approved = peer_reader.publication();
        assert_eq!(approved.revision, before.revision + 2);
        assert_eq!(approved.control.ledger.epoch, 0);
        let planned = operator_exchange(&mut socket, &next);
        let plan = operator_known(&planned, "policy-promotion-next");
        assert_eq!(field(plan, "can_promote").as_bool(), Some(true));
        let command = live_governor::protocol::json(field(plan, "action"));
        let result = operator_exchange(&mut socket, &command);
        let receipt = operator_known(&result, "policy-promotion");
        let knowledge = field(field(field(&result, "result"), "value"), "knowledge");
        let predecessor = field(receipt, "before");
        let acknowledged = field(knowledge, "basis");
        let number = |value, key| field(value, key).as_str().unwrap().parse::<u64>().unwrap();
        // The acknowledged receipt isolates the one promotion event even if
        // a paid topology check advances the live journal before inspection.
        for (key, value) in [
            ("journal_revision", approved.revision),
            ("control_sequence", approved.control.sequence),
            ("authority_epoch", approved.control.ledger.epoch),
        ] {
            assert_eq!(number(predecessor, key), value);
            assert_eq!(number(acknowledged, key), value + 1);
        }
        assert_eq!(number(predecessor, "policy_generation"), 1);
        assert_eq!(number(acknowledged, "policy_generation"), 2);
        assert_eq!(number(receipt, "candidate_policy_generation"), 2);
        assert_eq!(number(predecessor, "campaign"), CAMPAIGN);
        assert_eq!(number(acknowledged, "campaign"), CAMPAIGN);
        assert_eq!(
            field(acknowledged, "recorded_at"),
            field(predecessor, "recorded_at")
        );
        assert!(field(receipt, "cancelled").as_array().unwrap().is_empty());
        assert_eq!(number(receipt, "refunded_units"), 0);
        let after = peer_reader.publication();
        assert_eq!(after.control.ledger.epoch, 1);
        assert_eq!(
            (after.executions, after.control.ledger.charged),
            (before.executions, before.control.ledger.charged)
        );
        assert!(
            !source.exists(),
            "policy promotion cannot acquire replacement evidence"
        );
        if let Some(peer) = &mut evaluator {
            let (accepted, receipt) = peer.operation("label", REQUESTS[0]);
            assert!(accepted, "{}", String::from_utf8_lossy(&receipt));
            assert_eq!(field(&json(&receipt), "status").as_str(), Some("applied"));
            assert!(
                !source.exists(),
                "delayed evaluation cannot refresh original evidence"
            );
        }
        wait_flag(
            &refreshed,
            "promotion did not emit a fresh original-source envelope",
        );
        write_complete(&source, fresh_source);
        release_actor.store(true, Ordering::Release);
        wait(&next_human);
        assert_eq!(
            peer_reader.publication().executions,
            1,
            "policy approval must not replace the second human effect key"
        );
        if let Some(mut peer) = evaluator.take() {
            let (accepted, receipt) = peer.operation("label", REQUESTS[1]);
            assert!(accepted, "{}", String::from_utf8_lossy(&receipt));
            assert_eq!(field(&json(&receipt), "status").as_str(), Some("applied"));
            assert_eq!(peer_reader.publication().executions, 1);
            peer.finish();
        }
        let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
        assert_eq!(operator_exchange(&mut socket, &command), result);
        assert_eq!(
            fs::read(directory.join("store/delivery.bin")).unwrap(),
            canonical
        );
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
            if human_ready.load(Ordering::Acquire) {
                humans.decisions[1] = Some(if later == LaterRelease::Reject {
                    ReviewDecision::Reject
                } else {
                    ReviewDecision::Approve
                });
            }
            humans.poll();
            crate::workflow::clock()
        },
        &mut output,
    );
    operator_peer.join().unwrap();
    governor_child.finish();
    let references = output
        .documents
        .iter()
        .map(|document| {
            let Command::Submit { request, proposal } = decode_command(document).unwrap() else {
                unreachable!()
            };
            (request, proposal)
        })
        .collect::<Vec<_>>();
    let (_, old) = references
        .iter()
        .find(|(request, proposal)| *request == REQUESTS[1] && proposal.expected_policy_epoch == 0)
        .unwrap();
    let (_, fresh) = references
        .iter()
        .find(|(request, proposal)| *request == REQUESTS[1] && proposal.expected_policy_epoch == 1)
        .unwrap();
    assert_eq!(
        (&old.payload, old.target, old.units, old.deadline),
        (&fresh.payload, fresh.target, fresh.units, fresh.deadline)
    );
    let packets = humans.join();
    let replies = output.join();
    assert!(executed(&replies[0]));
    let first = packets[0].as_ref().unwrap();
    let second = packets[1].as_ref().unwrap();
    assert_ne!(first.binding().session, second.binding().session);
    assert_eq!(first.action().spec().policy_epoch, 0);
    assert_eq!(
        (
            second.action().spec().policy_epoch,
            second.policy_generation()
        ),
        (1, 2)
    );
    assert_eq!(second.views().len(), 2);
    let stream = reader.stream();
    if later == LaterRelease::Approve {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(replies.len(), if finish { 3 } else { 2 });
        assert!(replies.iter().all(executed));
        assert_eq!(
            (
                stream.publication.executions,
                stream.publication.payload.as_slice()
            ),
            (if finish { 3 } else { 2 }, b"AA".as_slice())
        );
        assert_eq!(stream.confirmed.finished(), finish);
        assert_eq!(stream.publication.control.ledger.epoch, 1);
        assert_eq!(
            stream.publication.control.ledger.charged,
            packets
                .iter()
                .flatten()
                .map(|packet| packet.action().spec().units)
                .sum::<u64>()
        );
        if finish {
            let packet = packets[2].as_ref().unwrap();
            assert_eq!(
                (
                    packet.action().spec().policy_epoch,
                    packet.policy_generation()
                ),
                (1, 2)
            );
            assert!(
                ReleaseFrame::decode(&packet.action().spec().payload)
                    .unwrap()
                    .is_finish()
            );
        }
    } else {
        assert!(result.is_err());
        assert_eq!(replies.len(), 2);
        assert!(!executed(&replies[1]));
        assert!(packets[2].is_none());
        assert_eq!(
            (
                stream.publication.executions,
                stream.publication.payload.as_slice()
            ),
            (1, b"A".as_slice())
        );
        assert!(!stream.confirmed.finished());
        assert_eq!(stream.publication.control.ledger.epoch, 1);
        assert_eq!(
            stream.publication.control.ledger.charged,
            first.action().spec().units
        );
    }
    assert_eq!(stream.publication.control.ledger.reserved, 0);
    assert_eq!(
        stream.publication.control.ledger.available + stream.publication.control.ledger.charged,
        reader.profile.delivery.total
    );
    assert_eq!(stream.confirmed, stream.published);
    assert!(stream.pending.is_none());
    let numerical = reader.progress(8).numerical.numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (8, 4));
    reader.no_generation(9);
    let saved = checkpoint(root, 1);
    assert_eq!(
        saved.history_anchor().revision(),
        stream.publication.revision
    );
    assert!(
        saved.work().checks
            >= if later == LaterRelease::Approve {
                if finish { 7 } else { 5 }
            } else {
                4
            }
    );
    assert!(
        saved.work().checks <= 32,
        "policy promotion cannot renew the source allowance"
    );
    if let Some(socket) = evaluator_socket {
        assert!(!socket.exists());
        for (serial, request, generation) in [(1, REQUESTS[0], 1), (2, REQUESTS[1], 2)] {
            let case =
                json(&fs::read(evaluator_root.0.join(format!("case-{serial}.json"))).unwrap());
            let value = field(field(&case, "knowledge"), "value");
            assert_eq!(
                field(value, "round")
                    .as_str()
                    .unwrap()
                    .parse::<u64>()
                    .unwrap(),
                request
            );
            assert_eq!(
                field(value, "policy_generation")
                    .as_str()
                    .unwrap()
                    .parse::<u64>()
                    .unwrap(),
                generation
            );
        }
    }
    assert!(!governor_socket.exists());
    assert!(!operator_socket.exists());
    closed(&profiles, &reviewer);
    (reader, reviewer, packets.into())
}

#[test]
fn governed_topology_custody_refuses_aliases_and_actor_credentials_before_work() {
    for defect in [
        "actor",
        "later actor socket",
        "source input",
        "source output",
        "history output",
    ] {
        let root = Root::new();
        let (config, entries, reviewer) = selected(&root, true);
        let mut custody = selection(&root, &config, Mode::Create, true);
        let pid = if defect == "actor" {
            entries[2].actor.actor.pid().unwrap()
        } else {
            std::process::id().checked_add(10_000).unwrap()
        };
        let (governor, _) = selections(&root, &entries[0].actor, pid);
        if defect != "actor" {
            let socket = match defect {
                "later actor socket" => entries[2].actor.socket.clone(),
                "source input" => root.0.join("graph-1.json"),
                "source output" => root.0.join("source-1"),
                "history output" => root.0.join("history-1"),
                _ => unreachable!(),
            };
            let path = root.0.join("governor.json");
            let document = fs::read_to_string(&path).unwrap();
            let original = live_governor::protocol::quote(governor.socket.to_str().unwrap());
            let changed = live_governor::protocol::quote(socket.to_str().unwrap());
            assert_eq!(document.matches(&original).count(), 1);
            fs::write(path, document.replacen(&original, &changed, 1)).unwrap();
        }
        let store = config.store.clone();
        let source = fs::read(config.source.path()).unwrap();
        let graph_before = fs::read(root.0.join("graph-1.json")).unwrap();
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let mut output = Vec::new();
        let result = custody
            .select_governance(&config, governance_paths(&root, None))
            .and_then(|()| {
                mediated::run(
                    config,
                    entries,
                    &reviewer,
                    None,
                    Mode::Create,
                    &custody,
                    || panic!("invalid {defect} custody reached a clock"),
                    &mut output,
                )
            });
        assert!(result.is_err(), "{defect}");
        assert!(!store.exists() && output.is_empty());
        assert!(!root.0.join("source-1").exists() && !root.0.join("history-1").exists());
        assert_eq!(fs::read(root.0.join("evidence.json")).unwrap(), source);
        assert_eq!(fs::read(root.0.join("graph-1.json")).unwrap(), graph_before);
        closed(&profiles, &reviewer);
    }
}
