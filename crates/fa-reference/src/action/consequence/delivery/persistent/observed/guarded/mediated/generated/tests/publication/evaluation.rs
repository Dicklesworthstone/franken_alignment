//! Real checked publication and original evaluator/topology custody compose.
//! Fixture models test the boundaries, not the quality of independent labels.
use super::*;
use crate::action::consequence::delivery::persistent::observed::{
    guarded::evaluation::andon::{
        FileAndonRecoveryRequirements, generated::FileMediatedAndonGeneratedSourceRecovery,
    },
    publication::{
        PublicationBasis,
        capture::PublicationInputFile,
        witnesses::producer::{PublicationProducerImage, PublicationProducerProfile},
    },
};
use crate::action::consequence::oversight::{
    credibility::{Assessment, Fraction, GroundTruth},
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
};

fn joint_accounting() -> JointPromotionPolicy {
    JointPromotionPolicy::new(
        50,
        1,
        Fraction {
            numerator: 0,
            denominator: 1,
        },
        Fraction {
            numerator: 1,
            denominator: 1,
        },
        JointReplayBudget::default(),
    )
    .unwrap()
}

// 0 is marginal evaluation; 1 adds Andon; 2 adds joint owned-round accounting.
fn create_evaluated(
    root: &Directory,
    selected: GeneratedSourceProfile,
    kind: u8,
) -> (FileOversight, FileMediatedRoles) {
    let mut evaluation = FileGeneratedEvaluationConfig::new(accounting::protocol())
        .with_campaigns(campaigns())
        .unwrap();
    if kind != 0 {
        evaluation = evaluation.with_andon(accounting::config()).unwrap();
    }
    if kind == 2 {
        evaluation = evaluation.with_joint(joint_accounting()).unwrap();
    }
    FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
        root.store(),
        profile(),
        fixtures::stopped_config(),
        tokenizer(false),
        selected,
        evaluation,
        graph(1),
    )
    .unwrap()
}

fn label(host: &mut FileOversight, roles: &FileMediatedRoles, truth: GroundTruth) {
    let ticket = host.evaluation_ticket(100).unwrap();
    let revision = host.revision();
    assert!(
        roles
            .evaluator
            .as_ref()
            .unwrap()
            .assess(
                host,
                revision,
                &ticket,
                Assessment {
                    origin: 1,
                    evidence_id: [17; 32],
                    truth
                }
            )
            .unwrap()
    );
}

fn dispatched(
    root: &Directory,
    selected: GeneratedSourceProfile,
    kind: u8,
) -> (
    FileOversight,
    FileMediatedRoles,
    std::rc::Rc<EvidenceSnapshot>,
    u64,
    Keys,
) {
    let (mut host, roles) = create_evaluated(root, selected, kind);
    assert!(roles.oversight.policy_governor.is_some());
    assert!(roles.evaluator.is_some() && roles.consistency_observer.is_none());
    assert_eq!(host.held_out_joint_policy().unwrap(), None);
    assert_eq!(
        host.machine.broker.joint_credibility_policy(),
        (kind == 2).then(joint_accounting)
    );
    let captured = host
        .refresh_file_source(host.revision(), &mut source(root), ElapsedTick(1))
        .unwrap();
    refresh_feed(&mut host, root);
    certify(&mut host, &roles.topology_observer, graph(1));
    let intent = command(&host, 7, request(b"ab", 2));
    host.generate_decoder_text(host.revision(), intent).unwrap();
    let attempt = submit(&mut host, captured.snapshot().clone());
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
    let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
    label(&mut host, &roles, GroundTruth::Censored);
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

struct Requirements {
    original: FileMediatedRequirements,
    accounted: Option<FileAndonRecoveryRequirements>,
}

fn requirements(host: &FileOversight, kind: u8) -> Requirements {
    let mut original = super::super::expected(host, true);
    original.oversight.guards.campaigns = Some(campaigns());
    original.evaluation = Some(accounting::protocol());
    let accounted = if kind == 0 {
        None
    } else {
        let mut expected = FileAndonRecoveryRequirements::new(
            original.oversight.clone(),
            accounting::config(),
            host.andon_ledger()
                .unwrap()
                .windows()
                .values()
                .map(|state| state.budget)
                .collect(),
            host.andon_source().unwrap().revision(),
        )
        .unwrap()
        .require_publication(publication(selection(false, true)).limits)
        .unwrap();
        if kind == 2 {
            expected = expected.require_joint(joint_accounting()).unwrap();
        }
        Some(expected)
    };
    Requirements {
        original,
        accounted,
    }
}

enum Recovery {
    Marginal(FileMediatedGeneratedSourceRecovery),
    Accounted(FileMediatedAndonGeneratedSourceRecovery),
}

impl Recovery {
    fn progress(&self) -> FileGeneratedSourceRecoveryProgress {
        match self {
            Self::Marginal(run) => run.progress(),
            Self::Accounted(run) => run.progress(),
        }
    }

    fn ready(&mut self) {
        assert_eq!(self.progress().attempted_events, 0);
        while self.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
            let before = self.progress();
            let after = match self {
                Self::Marginal(run) => run.advance(before.replayed_events, 1),
                Self::Accounted(run) => run.advance(before.replayed_events, 1),
            }
            .unwrap();
            assert_eq!(after.replayed_events, before.replayed_events + 1);
            assert_eq!(after.attempted_events, after.replayed_events);
        }
        assert_eq!(
            self.progress().status,
            FileGeneratedSourceRecoveryStatus::Ready
        );
    }

    fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        match self {
            Self::Marginal(run) => run.finish(),
            Self::Accounted(run) => run.finish(),
        }
    }

    fn stop(self, request: StopRequest) -> FileAdmissionStoppedHistory {
        match self {
            Self::Marginal(run) => run.finish_admission_stop(request),
            Self::Accounted(run) => run.finish_admission_stop(request),
        }
        .unwrap()
    }

    fn stop_request(&self) -> StopRequest {
        match self {
            Self::Marginal(run) => run.stop_request(701),
            Self::Accounted(run) => run.stop_request(701),
        }
        .unwrap()
    }

    fn fail_storage_once(&self, barrier: JournalIo) {
        match self {
            Self::Marginal(run) => run.fail_storage_once(barrier),
            Self::Accounted(run) => run.fail_storage_once(barrier),
        }
    }
}

fn begin(
    root: &Directory,
    selected: GeneratedSourceProfile,
    expected: &Requirements,
    anchor: &FileHistoryAnchor,
) -> Result<Recovery, JournalError> {
    if let Some(accounted) = &expected.accounted {
        FileOversight::begin_open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
            root.store(),
            profile(),
            accounted,
            &expected.original.topology,
            &fixtures::stopped_config(),
            &tokenizer(false),
            selected,
            &accounting::protocol(),
            anchor,
        )
        .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
        .map(Recovery::Accounted)
    } else {
        FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
            root.store(),
            profile(),
            &expected.original,
            &fixtures::stopped_config(),
            &tokenizer(false),
            selected,
            anchor,
        )
        .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
        .map(Recovery::Marginal)
    }
}

#[test]
fn evaluated_native_feed_publication_keeps_both_final_vetoes_and_original_labels() {
    for kind in 0..3 {
        for fallback in [false, true] {
            for changed in 0..3 {
                let root = Directory::new();
                let selected = selection(false, fallback);
                let (mut host, roles, captured, attempt, keys) = dispatched(&root, selected, kind);
                let numerical = host.decoder_inspection().unwrap().numerical;
                let charged = host.inspect().control.ledger.charged;
                let cut = host.delivery_mediation(attempt).unwrap().cloned().unwrap();
                assert!(charged > 0);
                label(&mut host, &roles, GroundTruth::Benign);
                if changed == 1 {
                    let update = FileMediationUpdate {
                        operation: 901,
                        expected_generation: 1,
                        expected_authority_epoch: host.inspect().control.ledger.epoch,
                        next: None,
                    };
                    let revision = host.revision();
                    roles
                        .topology_observer
                        .update(&mut host, revision, &update)
                        .unwrap();
                } else if changed == 2 {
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
                    changed == 0
                );
                assert_eq!(host.inspect().executions, u64::from(changed == 0));
                assert_eq!(host.inspect().control.ledger.charged, charged);
                assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
                assert_eq!(host.delivery_mediation(attempt).unwrap(), Some(&cut));
                assert_eq!(host.evaluation_history(100).unwrap().len(), 2);
                assert_eq!(
                    host.reconcile(host.revision(), attempt).unwrap(),
                    Reconciliation::Resolved(outcome)
                );
                let expected = requirements(&host, kind);
                let anchor = host.history_anchor().unwrap();
                let report = host.credibility_report().unwrap();
                let ledger = (kind != 0).then(|| host.andon_ledger().unwrap().clone());
                drop(host);
                let mut run = begin(&root, selected, &expected, &anchor).unwrap();
                run.ready();
                let (host, recovered) = run.finish().unwrap();
                assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
                assert_eq!(host.credibility_report().unwrap(), report);
                if let Some(ledger) = ledger {
                    assert_eq!(host.andon_ledger().unwrap(), &ledger);
                }
                assert_eq!(host.evaluation_history(100).unwrap().len(), 2);
                assert_eq!(
                    host.stream_snapshot().unwrap().confirmed.message_count(),
                    usize::from(changed == 0)
                );
                assert_eq!(
                    host.publication_snapshot_fallback_enabled().unwrap(),
                    fallback
                );
                assert_eq!(
                    recovered.evaluator.as_ref().unwrap().check_owner(&host),
                    Ok(())
                );
                assert!(recovered.oversight.policy_governor.is_some());
                assert!(!host.mediation_snapshot().unwrap().available);
            }
        }
    }
}

#[test]
fn evaluated_full_publication_contract_substitutions_refuse_before_replay_or_cleanup() {
    for kind in 0..3 {
        let root = Directory::new();
        let selected = selection(false, true);
        let (host, _, _, _, _) = dispatched(&root, selected, kind);
        let expected = requirements(&host, kind);
        let anchor = host.history_anchor().unwrap();
        let original = bytes(&host);
        drop(host);
        let staging = root.store().join("delivery.pending");
        fs::write(&staging, b"retain original staged work").unwrap();
        for changed in 0..11 {
            let mut bad = selected;
            let GeneratedSourcePublication::Checked(publication) = &mut bad.publication else {
                unreachable!()
            };
            match changed {
                0 => publication.feed = None,
                1 => publication.feed.as_mut().unwrap().changes.source += 1,
                2 => publication.feed.as_mut().unwrap().changes.after += 1,
                3 => publication.feed.as_mut().unwrap().changes.lookup.steps += 1,
                4 => publication.feed.as_mut().unwrap().changes.lookup.bytes += 1,
                5 => publication.feed.as_mut().unwrap().freshness.clock_domain += 1,
                6 => publication.feed.as_mut().unwrap().freshness.max_age_ticks += 1,
                7 => publication.feed.as_mut().unwrap().snapshot_fallback = false,
                8 => publication.limits.validation.steps += 1,
                9 => publication.reserve = None,
                _ => {
                    bad.publication = GeneratedSourcePublication::Joint {
                        publication: *publication,
                        policy: joint(1),
                    }
                }
            }
            assert!(
                begin(&root, bad, &expected, &anchor).is_err(),
                "kind {kind}, changed {changed}"
            );
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                original
            );
            assert_eq!(fs::read(&staging).unwrap(), b"retain original staged work");
        }
        let mut run = begin(&root, selected, &expected, &anchor).unwrap();
        run.ready();
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
        assert_eq!(fs::read(&staging).unwrap(), b"retain original staged work");
        let (host, roles) = run.finish().unwrap();
        assert!(roles.evaluator.is_some());
        assert!(host.publication_snapshot_fallback_enabled().unwrap());
        assert_eq!(
            host.revision(),
            expected.original.oversight.minimum.journal_revision + 1
        );
    }
}

#[test]
fn evaluated_feed_recovery_and_stop_preserve_unknown_charges_and_native_spending() {
    for kind in 0..3 {
        for stop in [false, true] {
            let root = Directory::new();
            let selected = selection(false, true);
            let (mut host, old_roles, _, attempt, _) = dispatched(&root, selected, kind);
            assert_eq!(
                host.reconcile(host.revision(), attempt).unwrap(),
                Reconciliation::AwaitingResolution
            );
            let before = host.inspect();
            let numerical = host.decoder_inspection().unwrap().numerical;
            let source = host.file_source_status().unwrap();
            let report = host.credibility_report().unwrap();
            let old_ticket = host.evaluation_ticket(100).unwrap();
            let mut expected = requirements(&host, kind);
            let anchor = host.history_anchor().unwrap();
            drop(host);
            let mut run = begin(&root, selected, &expected, &anchor).unwrap();
            run.ready();
            if stop {
                let request = run.stop_request();
                let stopped = run.stop(request);
                assert_eq!(stopped.appended_events(), 2);
                assert_eq!(
                    stopped.snapshot().control.ledger.charged,
                    before.control.ledger.charged
                );
                assert_eq!(
                    stopped.snapshot().control.ledger.stages,
                    before.control.ledger.stages
                );
                assert!(!stopped.progress().drained());
                expected.original.topology.available = false;
                let mut run = begin(&root, selected, &expected, stopped.history_anchor()).unwrap();
                run.ready();
                assert_eq!(run.stop_request(), request);
                let repeated = run.stop(request);
                assert_eq!(repeated.appended_events(), 0);
                assert_eq!(repeated.snapshot(), stopped.snapshot());
                assert_eq!(repeated.history_anchor(), stopped.history_anchor());
            } else {
                let (mut host, recovered) = run.finish().unwrap();
                assert_eq!(
                    host.inspect().control.ledger.charged,
                    before.control.ledger.charged
                );
                assert_eq!(
                    host.inspect().control.ledger.stages,
                    before.control.ledger.stages
                );
                assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
                assert_eq!(host.credibility_report().unwrap(), report);
                assert_eq!(host.file_source_status().unwrap().policy, source.policy);
                assert_eq!(host.file_source_status().unwrap().producer, source.producer);
                assert!(!host.clock_ready());
                assert!(!host.mediation_snapshot().unwrap().available);
                assert!(host.mediation_snapshot().unwrap().accepted.is_none());
                assert!(host.capture_file_policy_state().is_err());
                assert_eq!(
                    old_roles.evaluator.as_ref().unwrap().check_owner(&host),
                    Err(Error::Binding.into())
                );
                let revision = host.revision();
                assert_eq!(
                    recovered.evaluator.as_ref().unwrap().assess(
                        &mut host,
                        revision,
                        &old_ticket,
                        Assessment {
                            origin: 1,
                            evidence_id: [17; 32],
                            truth: GroundTruth::Benign
                        }
                    ),
                    Err(Error::Binding.into())
                );
                host.observe_time(host.revision(), ElapsedTick(40)).unwrap();
                label(&mut host, &recovered, GroundTruth::Benign);
                assert_eq!(host.evaluation_history(100).unwrap().len(), 2);
                assert_eq!(
                    host.inspect().control.ledger.charged,
                    before.control.ledger.charged
                );
                assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
                assert!(!host.mediation_snapshot().unwrap().available);
                assert_eq!(host.inspect().executions, 0);
            }
        }
    }
}

#[test]
fn evaluated_feed_fence_storage_failure_returns_no_partial_roles_or_refunds() {
    for kind in [0, 2] {
        for barrier in [
            JournalIo::Stage,
            JournalIo::Write,
            JournalIo::FileSync,
            JournalIo::Rename,
            JournalIo::DirectorySync,
        ] {
            let root = Directory::new();
            let selected = selection(false, true);
            let (host, _, _, _, _) = dispatched(&root, selected, kind);
            let expected = requirements(&host, kind);
            let anchor = host.history_anchor().unwrap();
            let original = bytes(&host);
            let fenced = journal::encode_appended(
                &profile(),
                host.store.identity(),
                &host.events,
                &Event::Core(BaseEvent::Fence),
            )
            .unwrap();
            drop(host);
            let mut run = begin(&root, selected, &expected, &anchor).unwrap();
            run.ready();
            run.fail_storage_once(barrier);
            assert!(
                matches!(run.finish(), Err(JournalError::Io(failure)) if failure.operation == barrier)
            );
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                if barrier == JournalIo::DirectorySync {
                    fenced
                } else {
                    original
                }
            );
        }
    }
}

#[test]
fn evaluated_topology_snapshot_fallback_requires_real_reacquisition_at_each_boundary() {
    for fallback in [false, true] {
        for insert in [false, true] {
            let root = Directory::new();
            let (mut host, roles) = create_evaluated(&root, selection(false, fallback), 2);
            let captured = host
                .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
                .unwrap();
            certify(&mut host, &roles.topology_observer, graph(1));
            let intent = command(&host, 7, request(b"ab", 2));
            host.generate_decoder_text(host.revision(), intent).unwrap();
            let attempt = submit(&mut host, captured.snapshot().clone());
            let action = host.request_action(91).unwrap().clone();
            let producer = PublicationProducerProfile {
                source: 41,
                scope: profile().delivery.scope,
                feed: 71,
                clock_domain: profile().delivery.clock_domain,
                after: 0,
            };
            let mut image =
                PublicationProducerImage::new(producer, observations(1, &[0]), ElapsedTick(1))
                    .unwrap();
            host.bind_publication_file_source(
                host.revision(),
                attempt,
                image.capture(attempt, &action).unwrap(),
                vec![
                    WitnessRequest::ExactValue {
                        key: 0,
                        role: QueryRole::Subject,
                    },
                    WitnessRequest::AbsentKey { key: 1 },
                ],
            )
            .unwrap();
            // The real producer derives and evicts unrelated notices. No caller
            // supplies a completeness claim or invents a missing feed prefix.
            for revision in 2..=131 {
                let other = if revision % 2 == 0 { 2 } else { 3 };
                image = image
                    .advance(
                        image.generation(),
                        observations(revision, &[0, other]),
                        ElapsedTick(1),
                    )
                    .unwrap();
            }
            assert!(image.batch().after() > 0);
            let path = root.store().with_file_name("evaluated-producer.bin");
            fs::write(&path, image.to_bytes().unwrap()).unwrap();
            let witness =
                PublicationInputFile::from_producer(&path, producer, attempt, &action).unwrap();
            let feed = PublicationFeedFile::from_producer(&path, producer).unwrap();
            let refresh = host.refresh_publication_from_producer(
                host.revision(),
                attempt,
                &witness,
                &feed,
                || ElapsedTick(1),
            );
            if !fallback {
                assert_eq!(refresh, Err(JournalError::Contract(Error::Incomplete)));
                assert_eq!(host.inspect().executions, 0);
                assert_eq!(host.inspect().control.ledger.charged, 0);
                continue;
            }
            let (_, report) = refresh.unwrap().unwrap();
            assert!(!report.status.complete());
            assert_eq!(report.freshness.eligibility, Err(Error::Incomplete));
            assert!(report.changes.is_empty());
            let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
            label(&mut host, &roles, GroundTruth::Benign);
            let before = host.inspect();
            assert_eq!(
                host.dispatch(
                    host.revision(),
                    &keys.automatic,
                    &keys.human,
                    &keys.action,
                    &keys.inputs,
                    captured.snapshot().clone()
                ),
                Err(JournalError::Contract(Error::Incomplete))
            );
            assert_eq!(host.inspect(), before);
            host.refresh_publication_from_producer(
                host.revision(),
                attempt,
                &witness,
                &feed,
                || ElapsedTick(1),
            )
            .unwrap()
            .unwrap();
            host.dispatch(
                host.revision(),
                &keys.automatic,
                &keys.human,
                &keys.action,
                &keys.inputs,
                captured.snapshot().clone(),
            )
            .unwrap();
            if insert {
                image = image
                    .advance(
                        image.generation(),
                        observations(132, &[0, 1, 3]),
                        ElapsedTick(1),
                    )
                    .unwrap();
                fs::write(&path, image.to_bytes().unwrap()).unwrap();
            }
            host.refresh_publication_from_producer(
                host.revision(),
                attempt,
                &witness,
                &feed,
                || ElapsedTick(1),
            )
            .unwrap()
            .unwrap();
            let outcome = host
                .publish_checked(
                    host.revision(),
                    attempt,
                    Some(&keys.inputs),
                    captured.snapshot().clone(),
                    ElapsedTick(1),
                )
                .unwrap();
            assert_eq!(
                matches!(outcome.outcome, EndpointOutcome::Executed { .. }),
                !insert
            );
            assert_eq!(
                outcome.basis,
                if insert {
                    PublicationBasis::Rejected(Error::Stale)
                } else {
                    PublicationBasis::Revalidated
                }
            );
            assert!(!host.publication_change_status().unwrap().complete());
            assert_eq!(host.evaluation_history(100).unwrap().len(), 1);
            assert_eq!(
                host.reconcile(host.revision(), attempt).unwrap(),
                Reconciliation::Resolved(outcome.outcome)
            );
        }
    }
}
