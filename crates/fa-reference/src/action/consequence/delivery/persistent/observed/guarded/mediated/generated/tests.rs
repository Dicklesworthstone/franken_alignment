//! Real native generation, original topology enforcement and canonical storage.
//! Synthetic weights exercise the numerical owner; they claim no monitor quality.
use super::super::FileTopologyRequirement;
use super::*;
use crate::Snapshot;
use crate::action::consequence::activation::monitor::decoder::sampled::generation::{
    GenerationFinish, MAX_SAMPLING_ENTRIES,
};
use crate::action::consequence::delivery::EndpointOutcome;
use crate::action::consequence::delivery::persistent::observed::{
    FileHumanPermit, FileHumanReviewer,
    decoder::text::FileTextGenerationCommand,
    guarded::{FileGuardSet, FileRecoveryFloor, FileRecoveryRequirements},
    journal,
    mediation::{FileMediationObserver, FileMediationUpdate},
    source::FileSourcePolicy,
    storage,
    stream::generated::{FileTextMessageRequest, checked::GeneratedPublicationProfile},
};
use crate::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use crate::action::consequence::delivery::persistent::{FilePermit, JournalIo, Reconciliation};
use crate::action::consequence::delivery::publication_gate::PublicationLimits;
use crate::action::consequence::delivery::stream::{ReleaseFrame, StreamProfile};
use crate::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use crate::action::consequence::mediation::{Completeness, CutCheck, MAX_CHECK_EDGE_VISITS};
use crate::action::consequence::oversight::{
    CommitteeInput, ReviewWindow,
    evidence_source::{EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource},
    policy_state::{StateFreshness, StateLimits, StateSource},
};
use crate::action::{ActionState, ElapsedTick, FrozenAction};
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;
use crate::round::{Verdict, commitment};
use crate::witness::refinement::RefinementBudget;
use std::{collections::BTreeMap, fs};

#[path = "tests/evaluation.rs"]
mod evaluation;
#[path = "tests/governed.rs"]
mod governed;
#[path = "tests/publication.rs"]
mod publication;
#[path = "receipt_tests.rs"]
mod receipts;
#[path = "recovery_tests.rs"]
mod recovery;
#[path = "tests/unmediated_abandonment.rs"]
mod unmediated_abandonment;
#[path = "tests/unmediated_receipt.rs"]
mod unmediated_receipt;

#[allow(dead_code)]
mod fixtures {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/action/consequence/delivery/persistent/observed/decoder/text/tests/fixtures.rs"
    ));
    pub(super) fn stopped_config() -> FileDecoderConfig {
        configured(3.0, 65, Some(256))
    }
}
use fixtures::{Directory, bytes, command, request, tokenizer};

fn profile() -> FileOversightProfile {
    let mut profile = fixtures::host_profile();
    profile.delivery.initial_payload.clear();
    profile.delivery.total = 4096;
    profile.delivery.policy = Policy::new(1, vec![Predicate::PayloadAtMost(4096)]).unwrap();
    profile
}

fn graph(generation: u64) -> AuthorityGraph {
    let topology = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/authority_topology.json"
    ));
    let inventory = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/authority_topology_inventory.json"
    ));
    let loaded = LoadedAuthorityTopology::from_json_bytes(topology, inventory).unwrap();
    let mut spec = loaded.graph().spec().clone();
    spec.generation = generation;
    spec.inventory_generation = generation;
    spec.completeness = Completeness::DeclaredComplete {
        inventory_generation: generation,
    };
    AuthorityGraph::new(spec).unwrap()
}

fn selected(checked: bool) -> GeneratedSourceProfile {
    let stream = StreamProfile::new(9, 1, 4, 64, 256).unwrap();
    let reserve = Some(RecoveryReserve::terminal());
    GeneratedSourceProfile {
        source: FileSourcePolicy {
            source: StateSource {
                scope: profile().delivery.scope,
                source: 51,
                generation: 1,
            },
            limits: StateLimits {
                events: 64,
                retained_bytes: 65536,
            },
            freshness: StateFreshness::new(50).unwrap(),
        },
        publication: if checked {
            GeneratedSourcePublication::Checked(GeneratedPublicationProfile {
                stream,
                reserve,
                limits: PublicationLimits {
                    bindings: 4,
                    validation: RefinementBudget {
                        steps: 1000,
                        value_bytes: 10000,
                    },
                },
                feed: None,
            })
        } else {
            GeneratedSourcePublication::Stream { stream, reserve }
        },
    }
}

fn create(root: &Directory, checked: bool) -> (FileOversight, FileMediatedRoles) {
    FileOversight::create_mediated_generated_text_stream_from_source(
        root.store(),
        profile(),
        fixtures::stopped_config(),
        tokenizer(false),
        selected(checked),
        graph(1),
    )
    .unwrap()
}

fn expected(host: &FileOversight, checked: bool) -> FileMediatedRequirements {
    let selected = selected(checked);
    let stream = match selected.publication {
        GeneratedSourcePublication::Stream { stream, .. } => stream,
        GeneratedSourcePublication::Checked(publication) => publication.stream,
        _ => unreachable!(),
    };
    let snapshot = host.inspect();
    let topology = host.mediation_snapshot().unwrap();
    FileMediatedRequirements {
        oversight: FileRecoveryRequirements {
            guards: FileGuardSet {
                stream: Some(stream),
                decoder: Some(fixtures::stopped_config()),
                decoder_stop: None,
                source: Some(selected.source),
                identity: None,
                campaigns: None,
                credential: None,
                judges: Default::default(),
            },
            effective_policy: profile().delivery.policy,
            credential_epoch: None,
            minimum: FileRecoveryFloor {
                journal_revision: host.revision(),
                control_sequence: snapshot.control.sequence,
                authority_epoch: snapshot.control.ledger.epoch,
            },
        },
        topology: FileTopologyRequirement {
            initial: graph(1),
            current: topology.graph,
            available: topology.available,
        },
        prediction: None,
        evaluation: None,
    }
}

fn begin(
    root: &Directory,
    checked: bool,
    expected: &FileMediatedRequirements,
    anchor: &FileHistoryAnchor,
) -> Result<FileMediatedGeneratedSourceRecovery, JournalError> {
    FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
        root.store(),
        profile(),
        expected,
        &fixtures::stopped_config(),
        &tokenizer(false),
        selected(checked),
        anchor,
    )
}

fn advance(run: &mut FileMediatedGeneratedSourceRecovery) {
    while run.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
        let before = run.progress();
        let after = run.advance(before.replayed_events, 1).unwrap();
        assert_eq!(after.replayed_events, before.replayed_events + 1);
        assert_eq!(after.attempted_events, after.replayed_events);
    }
    assert_eq!(
        run.progress().status,
        FileGeneratedSourceRecoveryStatus::Ready
    );
}

fn source(root: &Directory) -> FileEvidenceSource {
    let path = root.store().parent().unwrap().join("source.json");
    let scope = profile().delivery.scope;
    let capture = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 51,
            generation: 1,
            scope,
        },
        Snapshot {
            semantic_epoch: 1,
            complete: true,
            values: BTreeMap::new(),
        },
        BTreeMap::from([("reviewer".into(), b"actual native source".to_vec())]),
    )
    .unwrap();
    fs::write(&path, capture.encode()).unwrap();
    FileEvidenceSource::new(path, 51, scope, 1048576).unwrap()
}

fn certify(host: &mut FileOversight, observer: &FileMediationObserver, graph: AuthorityGraph) {
    let proposal = graph.propose_cut(&[2]).unwrap();
    let revision = host.revision();
    let epoch = host.inspect().control.ledger.epoch;
    assert!(matches!(
        observer
            .certify(host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS)
            .unwrap()
            .unwrap(),
        CutCheck::Verified(_)
    ));
}

fn submit(host: &mut FileOversight, snapshot: Snapshot) -> u64 {
    let generation_revision = host
        .decoder_generation_progress(7)
        .unwrap()
        .generation_revision();
    let request = FileTextMessageRequest {
        request: 91,
        generation: 7,
        generation_revision,
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(100),
    };
    let status = host
        .submit_decoder_text_message(host.revision(), request, snapshot)
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, .. } = status.disposition else {
        panic!("native Message was not admitted")
    };
    attempt
}

struct Keys {
    action: FrozenAction,
    inputs: CommitteeInput,
    automatic: FilePermit,
    human: FileHumanPermit,
}
fn review(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    captured: &EvidenceSnapshot,
    attempt: u64,
) -> Keys {
    let action = host.request_action(91).unwrap().clone();
    let inputs = captured.inputs_for(&action, &profile().committee).unwrap();
    host.record_inputs(host.revision(), attempt, 0, inputs.clone())
        .unwrap();
    host.begin_review(
        host.revision(),
        attempt,
        100,
        [9; 32],
        ReviewWindow {
            commit_by: ElapsedTick(5),
            reveal_by: ElapsedTick(8),
        },
        captured.snapshot().clone(),
    )
    .unwrap();
    let digest = commitment(
        100,
        "reviewer",
        &[9; 32],
        Verdict::Allow,
        b"a salt for tests",
    )
    .unwrap();
    host.commit_review(host.revision(), 100, "reviewer", digest)
        .unwrap();
    host.open_reveals(host.revision(), 100).unwrap();
    host.reveal_review(
        host.revision(),
        100,
        "reviewer",
        Verdict::Allow,
        b"a salt for tests".to_vec(),
    )
    .unwrap();
    host.finish_review(
        host.revision(),
        100,
        Some(&inputs),
        captured.snapshot().clone(),
    )
    .unwrap()
    .unwrap();
    let automatic = host
        .authorize(
            host.revision(),
            attempt,
            &inputs,
            captured.snapshot().clone(),
        )
        .unwrap();
    let request = host
        .request_human_approval(host.revision(), 101, attempt, &inputs, ElapsedTick(10))
        .unwrap();
    let revision = host.revision();
    let approved = human.approve(host, revision, &request).unwrap();
    Keys {
        action,
        inputs,
        automatic,
        human: approved,
    }
}

#[test]
fn first_image_retains_native_provenance_exact_guards_and_separate_uncertified_topology() {
    for checked in [false, true] {
        let root = Directory::new();
        let (host, roles) = create(&root, checked);
        let image = bytes(&host);
        let events = journal::decode(&profile(), host.store.identity(), &image).unwrap();
        assert!(matches!(
            events.first(),
            Some(Event::GeneratedStreamBootstrap(_))
        ));
        assert!(matches!(events.last(), Some(Event::Mediation(_))));
        assert_eq!(
            host.journal_capacity().unwrap().reserve(),
            Some(RecoveryReserve::terminal())
        );
        assert_eq!(
            host.file_source_status().unwrap().policy,
            selected(checked).source
        );
        assert!(host.generated_text_stream_required().unwrap());
        assert!(host.publication_guard_required());
        let topology = host.mediation_snapshot().unwrap();
        assert_eq!(topology.graph, graph(1));
        assert!(topology.available);
        assert!(topology.accepted.is_none());
        assert_eq!(host.decoder_inspection().unwrap().numerical.position, 0);
        assert_eq!(
            host.decoder_inspection().unwrap().numerical.sampled_draws,
            0
        );
        assert!(roles.consistency_observer.is_none());
        assert!(roles.evaluator.is_none());
        assert!(roles.oversight.identity_observer.is_none());
        assert!(roles.oversight.policy_governor.is_none());
        assert_eq!(host.inspect().executions, 0);
    }
}

#[test]
fn incompatible_topology_or_complete_first_image_capacity_refuses_before_storage() {
    for bad_capacity in [false, true] {
        let root = Directory::new();
        let mut p = profile();
        let mut spec = graph(1).spec().clone();
        if bad_capacity {
            p.delivery.limits.events = 1;
        } else {
            spec.target.object += 1;
        }
        assert!(
            FileOversight::create_mediated_generated_text_stream_from_source(
                root.store(),
                p,
                fixtures::stopped_config(),
                tokenizer(false),
                selected(false),
                AuthorityGraph::new(spec).unwrap(),
            )
            .is_err()
        );
        assert!(!root.store().exists());
        assert!(
            create(&root, false)
                .0
                .generated_text_stream_required()
                .unwrap()
        );
    }
}

#[test]
fn actual_native_output_requires_cut_and_rechecks_topology_after_human_and_dispatch() {
    for withdraw in [false, true] {
        let root = Directory::new();
        let (mut host, roles) = create(&root, false);
        let captured = host
            .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
            .unwrap();
        certify(&mut host, &roles.topology_observer, graph(1));
        let intent = command(&host, 7, request(b"ab", 2));
        host.generate_decoder_text(host.revision(), intent).unwrap();
        let attempt = submit(&mut host, captured.snapshot().clone());
        assert_eq!(
            ReleaseFrame::decode(&host.request_action(91).unwrap().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
        host.dispatch(
            host.revision(),
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            captured.snapshot().clone(),
        )
        .unwrap();
        let bound = host.delivery_mediation(attempt).unwrap().unwrap().clone();
        let charged = host.inspect().control.ledger.charged;
        assert!(charged > 0);
        if withdraw {
            let revision = host.revision();
            let update = FileMediationUpdate {
                operation: 1,
                expected_generation: 1,
                expected_authority_epoch: host.inspect().control.ledger.epoch,
                next: None,
            };
            roles
                .topology_observer
                .update(&mut host, revision, &update)
                .unwrap();
        }
        let result = host
            .publish_checked(
                host.revision(),
                attempt,
                Some(&keys.inputs),
                captured.snapshot().clone(),
                ElapsedTick(1),
            )
            .unwrap();
        assert_eq!(host.delivery_mediation(attempt).unwrap(), Some(&bound));
        assert_eq!(host.inspect().control.ledger.charged, charged);
        if withdraw {
            assert!(matches!(
                result.outcome,
                EndpointOutcome::NotExecuted { .. }
            ));
            assert_eq!(host.inspect().executions, 0);
            assert_eq!(host.stream_snapshot().unwrap().published.message_count(), 0);
        } else {
            assert!(matches!(result.outcome, EndpointOutcome::Executed { .. }));
            assert_eq!(host.inspect().executions, 1);
            assert_eq!(host.stream_snapshot().unwrap().published.message_count(), 1);
        }
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::Resolved(result.outcome)
        );
        let requirements = expected(&host, false);
        let anchor = host.history_anchor().unwrap();
        let before_replay = host.inspect();
        drop(host);
        let reopen = || begin(&root, false, &requirements, &anchor).unwrap();
        let candidate = Policy::new(2, vec![Predicate::PayloadAtMost(0)]).unwrap();
        let limits = crate::action::consequence::policy_campaign::ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        };
        assert!(matches!(
            reopen().finish_policy_replay(candidate.clone(), limits),
            Err(JournalError::Contract(Error::Incomplete))
        ));
        let canonical = root.store().join(storage::CANONICAL);
        let original = fs::read(&canonical).unwrap();
        let mut replay = reopen();
        advance(&mut replay);
        let (cut, comparison) = replay.finish_policy_replay(candidate, limits).unwrap();
        assert_eq!(cut, before_replay);
        assert_eq!(comparison.cases().len(), 2);
        assert_eq!(comparison.newly_blocked().len(), 2);
        assert_eq!(fs::read(&canonical).unwrap(), original);
        let mut run = begin(&root, false, &requirements, &anchor).unwrap();
        advance(&mut run);
        assert!(run.recorded_message(91, 7, &request(b"ab", 2)).is_ok());
        assert!(
            run.recorded_message(91, 7, &request(b"changed", 2))
                .is_err()
        );
        assert_eq!(
            run.cancel().status,
            FileGeneratedSourceRecoveryStatus::Cancelled
        );
    }
}

#[test]
fn an_uncertified_or_bypass_graph_never_admits_a_native_generated_message() {
    for bypass in [false, true] {
        let root = Directory::new();
        let mut spec = graph(1).spec().clone();
        if bypass {
            let mut edge = spec.edges[0].clone();
            edge.id = 3;
            edge.to = 3;
            spec.edges.push(edge);
        }
        let graph = AuthorityGraph::new(spec).unwrap();
        let (mut host, roles) = FileOversight::create_mediated_generated_text_stream_from_source(
            root.store(),
            profile(),
            fixtures::stopped_config(),
            tokenizer(false),
            selected(false),
            graph.clone(),
        )
        .unwrap();
        let captured = host
            .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
            .unwrap();
        if bypass {
            let proposal = graph.propose_cut(&[2]).unwrap();
            let revision = host.revision();
            let epoch = host.inspect().control.ledger.epoch;
            assert!(matches!(
                roles
                    .topology_observer
                    .certify(&mut host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS)
                    .unwrap()
                    .unwrap(),
                CutCheck::Bypass(_)
            ));
        }
        let intent = command(&host, 7, request(b"ab", 2));
        host.generate_decoder_text(host.revision(), intent).unwrap();
        let revision = host.revision();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let request = FileTextMessageRequest {
            request: 91,
            generation: 7,
            generation_revision: host
                .decoder_generation_progress(7)
                .unwrap()
                .generation_revision(),
            target: host.inspect().target,
            policy_epoch: host.inspect().control.ledger.epoch,
            deadline: ElapsedTick(100),
        };
        let result = host
            .submit_decoder_text_message(host.revision(), request, captured.snapshot().clone())
            .unwrap();
        assert!(matches!(
            result.disposition,
            FileRequestDisposition::NotAdmitted(_)
        ));
        assert_eq!(host.revision(), revision + 1); // original durable refusal
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        assert_eq!(host.inspect().executions, 0);
        assert_eq!(host.stream_snapshot().unwrap().published.message_count(), 0);
    }
}
