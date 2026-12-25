//! Full publication contracts and original topology remain conjunctive through
//! native generation, both effect keys and exact anchored recovery.
use super::*;
use crate::action::consequence::delivery::persistent::observed::{
    credibility::{
        andon::tests as accounting,
        held_out_joint::{HeldOutJointBudget, HeldOutJointPolicy},
    },
    publication::{
        capture::heartbeat::feed::{PublicationFeedBatch, PublicationFeedFile},
        witnesses::{FilePublicationEvidence, FilePublicationInputs, FileWitnessInput},
    },
    stream::generated::checked::GeneratedPublicationFeed,
};
use crate::action::consequence::delivery::publication_gate::changes::{
    PublicationChangePolicy,
    freshness::{PublicationFreshnessPolicy, PublicationHeartbeat},
};
use crate::product_frontier::{
    FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use crate::witness::refinement::index::routing::RoutingBudget;
use crate::witness::{
    AdapterDomainInput, DomainClosure, DomainProjection, QueryRole, SnapshotEntry, WitnessRequest,
};

#[path = "publication/evaluation.rs"]
mod evaluation;

fn joint(generation: u64) -> HeldOutJointPolicy {
    HeldOutJointPolicy::new(
        70,
        generation,
        1,
        1,
        0,
        0,
        HeldOutJointBudget {
            cases: 8,
            member_outcomes: 32,
        },
    )
    .unwrap()
}

fn selection(held_out: bool, fallback: bool) -> GeneratedSourceProfile {
    let mut selected = super::selected(true);
    let GeneratedSourcePublication::Checked(mut publication) = selected.publication else {
        unreachable!();
    };
    publication.feed = Some(GeneratedPublicationFeed {
        changes: PublicationChangePolicy {
            source: 71,
            after: 0,
            lookup: RoutingBudget {
                steps: 1000,
                bytes: 10000,
            },
        },
        freshness: PublicationFreshnessPolicy {
            clock_domain: profile().delivery.clock_domain,
            max_age_ticks: 50,
        },
        snapshot_fallback: fallback,
    });
    selected.publication = if held_out {
        GeneratedSourcePublication::Joint {
            publication,
            policy: joint(1),
        }
    } else {
        GeneratedSourcePublication::Checked(publication)
    };
    selected
}

fn publication(selected: GeneratedSourceProfile) -> GeneratedPublicationProfile {
    match selected.publication {
        GeneratedSourcePublication::Checked(publication)
        | GeneratedSourcePublication::Joint { publication, .. } => publication,
        _ => unreachable!(),
    }
}

fn campaigns() -> FileCampaignRequirement {
    FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    }
}

fn create(
    root: &Directory,
    selected: GeneratedSourceProfile,
    governed: bool,
) -> (FileOversight, FileMediatedRoles) {
    if governed {
        FileOversight::create_mediated_generated_text_stream_from_source_governed(
            root.store(),
            profile(),
            fixtures::stopped_config(),
            tokenizer(false),
            selected,
            campaigns(),
            graph(1),
        )
        .unwrap()
    } else {
        FileOversight::create_mediated_generated_text_stream_from_source(
            root.store(),
            profile(),
            fixtures::stopped_config(),
            tokenizer(false),
            selected,
            graph(1),
        )
        .unwrap()
    }
}

fn requirements(host: &FileOversight, governed: bool) -> FileMediatedRequirements {
    let mut expected = super::expected(host, true);
    expected.oversight.guards.campaigns = governed.then(campaigns);
    expected.oversight.effective_policy = host.current_policy().unwrap().clone();
    expected
}

fn begin(
    root: &Directory,
    selected: GeneratedSourceProfile,
    expected: &FileMediatedRequirements,
    anchor: &FileHistoryAnchor,
) -> Result<FileMediatedGeneratedSourceRecovery, JournalError> {
    FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
        root.store(),
        profile(),
        expected,
        &fixtures::stopped_config(),
        &tokenizer(false),
        selected,
        anchor,
    )
    .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
}

fn observations(revision: u64, keys: &[u64]) -> FilePublicationInputs {
    let key = ProjectionKey {
        source: 40,
        branch: profile().delivery.scope.branch,
        projection: 7,
        source_epoch: 1,
    };
    let marker = TrustedClosingMarker {
        key,
        final_sequence: 1,
        marker_generation: 1,
    };
    let mut frontiers = ProductFrontiers::new(1, 4).unwrap();
    frontiers
        .accept(key, FrontierStage::Authenticated, 1)
        .unwrap();
    frontiers.record_close(marker).unwrap();
    FilePublicationInputs::new(
        Some(
            FileWitnessInput::new(
                revision,
                revision,
                20,
                AdapterDomainInput::new(
                    DomainProjection::new(40, 1, key),
                    DomainClosure::Closed(marker),
                ),
                keys.iter()
                    .map(|key| SnapshotEntry::new(*key, 1, b"original".to_vec()).unwrap())
                    .collect(),
                &frontiers,
            )
            .unwrap(),
        ),
        None,
    )
}

/// Checked publication refuses authorization until the exact original
/// observations are bound to the reviewed attempt.
pub(super) fn bind_original(host: &mut FileOversight, attempt: u64) {
    let original = observations(1, &[0]);
    host.bind_publication_evidence(
        host.revision(),
        attempt,
        FilePublicationEvidence::new(
            original.clone(),
            vec![
                WitnessRequest::ExactValue {
                    key: 0,
                    role: QueryRole::Subject,
                },
                WitnessRequest::AbsentKey { key: 1 },
            ],
        )
        .unwrap(),
    )
    .unwrap();
    host.record_publication_inputs(host.revision(), attempt, 0, Some(original))
        .unwrap();
}

fn refresh_feed(host: &mut FileOversight, root: &Directory) {
    let path = root.store().parent().unwrap().join("publication-feed.bin");
    let heartbeat = PublicationHeartbeat {
        source: 71,
        clock_domain: profile().delivery.clock_domain,
        generation: 1,
        through: 0,
        produced_at: ElapsedTick(1),
    };
    let batch = PublicationFeedBatch::new(heartbeat, 0, Vec::new()).unwrap();
    fs::write(&path, batch.to_bytes().unwrap()).unwrap();
    let feed = PublicationFeedFile::new(path, 71).unwrap();
    let report = host
        .refresh_publication_feed(host.revision(), &feed, || ElapsedTick(1))
        .unwrap()
        .unwrap();
    assert_eq!(report.freshness.eligibility, Ok(()));
}

fn dispatch(
    root: &Directory,
    selected: GeneratedSourceProfile,
    governed: bool,
) -> (
    FileOversight,
    FileMediatedRoles,
    std::rc::Rc<EvidenceSnapshot>,
    u64,
    Keys,
) {
    let (mut host, roles) = create(root, selected, governed);
    assert_eq!(
        host.held_out_joint_policy().unwrap(),
        match selected.publication {
            GeneratedSourcePublication::Joint { policy, .. } => Some(policy),
            _ => None,
        }
    );
    assert_eq!(host.policy_campaigns_required(), governed);
    assert_eq!(roles.oversight.policy_governor.is_some(), governed);
    assert!(roles.evaluator.is_none() && roles.consistency_observer.is_none());
    assert_eq!(
        host.machine.broker.credibility_changes().len(),
        0,
        "a baseline is not qualification"
    );
    let captured = host
        .refresh_file_source(host.revision(), &mut source(root), ElapsedTick(1))
        .unwrap();
    refresh_feed(&mut host, root);
    certify(&mut host, &roles.topology_observer, graph(1));
    let intent = command(&host, 7, request(b"ab", 2));
    host.generate_decoder_text(host.revision(), intent).unwrap();
    let attempt = submit(&mut host, captured.snapshot().clone());
    bind_original(&mut host, attempt);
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
    (host, roles, captured, attempt, keys)
}

#[test]
fn full_native_publication_keeps_topology_and_negative_witnesses_after_both_keys() {
    for held_out in [false, true] {
        for governed in [false, true] {
            for change in 0..3 {
                let root = Directory::new();
                let selected = selection(held_out, false);
                let (mut host, roles, captured, attempt, keys) =
                    dispatch(&root, selected, governed);
                let charged = host.inspect().control.ledger.charged;
                let numerical = host.decoder_inspection().unwrap().numerical;
                assert!(charged > 0);
                assert_eq!(
                    host.publication_validation_profile().unwrap(),
                    Some(publication(selected).limits)
                );
                let original_cut = host.delivery_mediation(attempt).unwrap().cloned().unwrap();
                if change == 1 {
                    let revision = host.revision();
                    let update = FileMediationUpdate {
                        operation: 901,
                        expected_generation: 1,
                        expected_authority_epoch: host.inspect().control.ledger.epoch,
                        next: None,
                    };
                    roles
                        .topology_observer
                        .update(&mut host, revision, &update)
                        .unwrap();
                } else if change == 2 {
                    host.record_publication_inputs(
                        host.revision(),
                        attempt,
                        1,
                        Some(observations(2, &[0, 1])),
                    )
                    .unwrap();
                }
                let outcome = host
                    .publish_checked(
                        host.revision(),
                        attempt,
                        Some(&keys.inputs),
                        captured.snapshot().clone(),
                        ElapsedTick(1),
                    )
                    .unwrap()
                    .outcome;
                assert_eq!(
                    matches!(outcome, EndpointOutcome::Executed { .. }),
                    change == 0
                );
                assert_eq!(host.inspect().executions, u64::from(change == 0));
                assert_eq!(host.inspect().control.ledger.charged, charged);
                assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
                assert_eq!(
                    host.delivery_mediation(attempt).unwrap(),
                    Some(&original_cut)
                );
                assert_eq!(
                    host.reconcile(host.revision(), attempt).unwrap(),
                    Reconciliation::Resolved(outcome)
                );
                assert_eq!(
                    host.stream_snapshot().unwrap().confirmed.message_count(),
                    usize::from(change == 0)
                );
            }
        }
    }
}

#[test]
fn full_publication_recovery_pins_every_original_selection_before_replay_or_cleanup() {
    let root = Directory::new();
    let selected = selection(true, true);
    let (host, _, _, _, _) = dispatch(&root, selected, true);
    let expected = requirements(&host, true);
    let anchor = host.history_anchor().unwrap();
    let canonical = bytes(&host);
    drop(host);
    let pending = root.store().join("delivery.pending");
    fs::write(&pending, b"retain the original staging bytes").unwrap();
    for changed in 0..12 {
        let mut bad = selected;
        let mut wrong = expected.clone();
        let GeneratedSourcePublication::Joint {
            publication,
            policy,
        } = &mut bad.publication
        else {
            unreachable!();
        };
        match changed {
            0 => *policy = joint(2),
            1 => {
                *policy = HeldOutJointPolicy::new(
                    70,
                    1,
                    2,
                    1,
                    0,
                    0,
                    HeldOutJointBudget {
                        cases: 8,
                        member_outcomes: 32,
                    },
                )
                .unwrap()
            }
            2 => publication.feed = None,
            3 => publication.feed.as_mut().unwrap().changes.source += 1,
            4 => publication.feed.as_mut().unwrap().changes.after += 1,
            5 => publication.feed.as_mut().unwrap().changes.lookup.steps += 1,
            6 => publication.feed.as_mut().unwrap().freshness.max_age_ticks += 1,
            7 => publication.feed.as_mut().unwrap().snapshot_fallback = false,
            8 => publication.limits.validation.steps += 1,
            9 => publication.reserve = None,
            10 => wrong.oversight.guards.campaigns = None,
            _ => bad.publication = GeneratedSourcePublication::Checked(*publication),
        }
        assert!(
            begin(&root, bad, &wrong, &anchor).is_err(),
            "changed contract {changed}"
        );
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&pending).unwrap(),
            b"retain the original staging bytes"
        );
    }
    let mut run = begin(&root, selected, &expected, &anchor).unwrap();
    assert_eq!(run.progress().attempted_events, 0);
    advance(&mut run);
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(&pending).unwrap(),
        b"retain the original staging bytes"
    );
    let (host, roles) = run.finish().unwrap();
    assert_eq!(
        host.revision(),
        expected.oversight.minimum.journal_revision + 1
    );
    assert_eq!(host.held_out_joint_policy().unwrap(), Some(joint(1)));
    assert!(host.publication_snapshot_fallback_enabled().unwrap());
    assert!(roles.oversight.policy_governor.is_some());
    assert!(!host.mediation_snapshot().unwrap().available);
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
}

#[test]
fn full_publication_recovery_keeps_unknown_charges_and_original_numerical_progress() {
    for held_out in [false, true] {
        for stop in [false, true] {
            let root = Directory::new();
            let selected = selection(held_out, true);
            let (mut host, _, _, attempt, _) = dispatch(&root, selected, true);
            assert_eq!(
                host.reconcile(host.revision(), attempt).unwrap(),
                Reconciliation::AwaitingResolution
            );
            let before = host.inspect();
            let numerical = host.decoder_inspection().unwrap().numerical;
            let source_before = host.file_source_status().unwrap();
            let expected = requirements(&host, true);
            let anchor = host.history_anchor().unwrap();
            let canonical = bytes(&host);
            drop(host);
            let mut run = begin(&root, selected, &expected, &anchor).unwrap();
            advance(&mut run);
            assert_eq!(
                run.inner
                    .verified_guarded_machine()
                    .unwrap()
                    .broker
                    .hosted_decoder()
                    .unwrap(),
                numerical
            );
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                canonical
            );
            if stop {
                let request = run.stop_request(701).unwrap();
                let stopped = run.finish_admission_stop(request).unwrap();
                assert_eq!(stopped.appended_events(), 2);
                assert_eq!(stopped.snapshot().revision, before.revision + 2);
                assert_eq!(
                    stopped.snapshot().control.ledger.charged,
                    before.control.ledger.charged
                );
                assert_eq!(
                    stopped.snapshot().control.ledger.stages,
                    before.control.ledger.stages
                );
                assert!(!stopped.progress().drained());
                let mut expected = expected;
                expected.topology.available = false;
                let mut retry =
                    begin(&root, selected, &expected, stopped.history_anchor()).unwrap();
                advance(&mut retry);
                let repeated = retry.finish_admission_stop(request).unwrap();
                assert_eq!(repeated.appended_events(), 0);
                assert_eq!(repeated.snapshot(), stopped.snapshot());
                assert_eq!(repeated.history_anchor(), stopped.history_anchor());
            } else {
                let (host, roles) = run.finish().unwrap();
                assert_eq!(host.revision(), before.revision + 1);
                assert_eq!(
                    host.inspect().control.ledger.charged,
                    before.control.ledger.charged
                );
                assert_eq!(
                    host.inspect().control.ledger.stages,
                    before.control.ledger.stages
                );
                assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
                assert_eq!(
                    host.file_source_status().unwrap().policy,
                    source_before.policy
                );
                assert_eq!(
                    host.file_source_status().unwrap().producer,
                    source_before.producer
                );
                assert!(host.file_source_status().unwrap().capture.closed.is_none());
                assert!(!host.clock_ready());
                assert!(!host.mediation_snapshot().unwrap().available);
                assert!(host.mediation_snapshot().unwrap().accepted.is_none());
                assert_eq!(host.inspect().executions, 0);
                assert!(roles.evaluator.is_none());
            }
        }
    }
}

#[test]
fn full_publication_recovery_storage_failures_never_return_partial_roles_or_clear_liabilities() {
    for barrier in [
        JournalIo::Stage,
        JournalIo::Write,
        JournalIo::FileSync,
        JournalIo::Rename,
        JournalIo::DirectorySync,
    ] {
        let root = Directory::new();
        let selected = selection(true, true);
        let (host, _, _, _, _) = dispatch(&root, selected, true);
        let expected = requirements(&host, true);
        let anchor = host.history_anchor().unwrap();
        let before = bytes(&host);
        let fenced = journal::encode_appended(
            &profile(),
            host.store.identity(),
            &host.events,
            &Event::Core(BaseEvent::Fence),
        )
        .unwrap();
        drop(host);
        let mut run = begin(&root, selected, &expected, &anchor).unwrap();
        advance(&mut run);
        run.fail_storage_once(barrier);
        assert!(matches!(run.finish(), Err(JournalError::Io(error)) if error.operation == barrier));
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            if barrier == JournalIo::DirectorySync {
                fenced
            } else {
                before
            }
        );
    }
}

#[test]
fn evaluated_topology_rejects_held_out_qualification_without_downgrading_checked_publication() {
    for fallback in [false, true] {
        let root = Directory::new();
        let evaluation = FileGeneratedEvaluationConfig::new(accounting::protocol());
        for evaluation in [
            evaluation.clone(),
            evaluation.clone().with_andon(accounting::config()).unwrap(),
        ] {
            assert!(
                FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                    root.store(),
                    profile(),
                    fixtures::stopped_config(),
                    tokenizer(false),
                    selection(true, fallback),
                    evaluation,
                    graph(1),
                )
                .is_err()
            );
            assert!(!root.store().exists());
        }
        let (host, roles) =
            FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                root.store(),
                profile(),
                fixtures::stopped_config(),
                tokenizer(false),
                super::selected(true),
                evaluation,
                graph(1),
            )
            .unwrap();
        assert!(roles.evaluator.is_some());
        let mut expected = super::expected(&host, true);
        expected.evaluation = Some(accounting::protocol());
        let anchor = host.history_anchor().unwrap();
        let canonical = bytes(&host);
        drop(host);
        assert!(begin(&root, selection(true, fallback), &expected, &anchor).is_err());
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            canonical
        );
        let mut run = begin(&root, super::selected(true), &expected, &anchor).unwrap();
        advance(&mut run);
        assert!(run.finish().unwrap().1.evaluator.is_some());
    }
}
