//! The same native numerical owner, original labels and independently held cut.
use super::*;
use crate::action::consequence::delivery::persistent::observed::{
    Machine,
    credibility::{FileIndependentEvaluator, andon::tests as accounting},
    guarded::evaluation::andon::{
        FileAndonRecoveryRequirements, generated::FileMediatedAndonGeneratedSourceRecovery,
    },
};
use crate::action::consequence::oversight::{
    credibility::{Assessment, GroundTruth},
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
};

fn joint() -> JointPromotionPolicy {
    use crate::action::consequence::oversight::credibility::Fraction;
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

fn create(root: &Directory, checked: bool, jointly: bool) -> (FileOversight, FileMediatedRoles) {
    let mut evaluation = FileGeneratedEvaluationConfig::new(accounting::protocol())
        .with_andon(accounting::config())
        .unwrap();
    if jointly {
        evaluation = evaluation.with_joint(joint()).unwrap();
    }
    FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
        root.store(),
        profile(),
        fixtures::stopped_config(),
        tokenizer(false),
        selected(checked),
        evaluation,
        graph(1),
    )
    .unwrap()
}

fn pending(root: &Directory, checked: bool, jointly: bool) -> (FileOversight, FileMediatedRoles) {
    let (mut host, roles) = create(root, checked, jointly);
    host.register_andon_window(
        host.revision(),
        crate::round::review::andon::AndonBudget {
            window: 2,
            start: 5,
            end: 100,
            ..accounting::budget()
        },
    )
    .unwrap();
    host.refresh_file_source(host.revision(), &mut source(root), ElapsedTick(1))
        .unwrap();
    certify(&mut host, &roles.topology_observer, graph(1));
    let intent = command(&host, 7, request(b"ab", 2));
    host.begin_decoder_text(host.revision(), intent).unwrap();
    host.advance_decoder_text(host.revision(), 7, 0).unwrap();
    (host, roles)
}

fn requirements(
    host: &FileOversight,
    checked: bool,
    jointly: bool,
) -> (FileAndonRecoveryRequirements, FileTopologyRequirement) {
    let original = super::expected(host, checked);
    let mut expected = FileAndonRecoveryRequirements::new(
        original.oversight,
        accounting::config(),
        host.andon_ledger()
            .unwrap()
            .windows()
            .values()
            .map(|state| state.budget)
            .collect(),
        host.andon_source().unwrap().revision(),
    )
    .unwrap();
    if checked {
        let GeneratedSourcePublication::Checked(publication) = selected(true).publication else {
            unreachable!();
        };
        expected = expected.require_publication(publication.limits).unwrap();
    }
    if jointly {
        expected = expected.require_joint(joint()).unwrap();
    }
    (expected, original.topology)
}

fn begin(
    root: &Directory,
    checked: bool,
    expected: &FileAndonRecoveryRequirements,
    topology: &FileTopologyRequirement,
    anchor: &FileHistoryAnchor,
) -> Result<FileMediatedAndonGeneratedSourceRecovery, JournalError> {
    FileOversight::begin_open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
        root.store(),
        profile(),
        expected,
        topology,
        &fixtures::stopped_config(),
        &tokenizer(false),
        selected(checked),
        &accounting::protocol(),
        anchor,
    )
}

fn ready(run: &mut FileMediatedAndonGeneratedSourceRecovery) {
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

fn assess(host: &mut FileOversight, evaluator: &FileIndependentEvaluator, truth: GroundTruth) {
    let ticket = host.evaluation_ticket(100).unwrap();
    let revision = host.revision();
    assert!(
        evaluator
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

#[test]
fn accounted_topology_recovery_keeps_pending_native_work_and_reissues_both_independent_roles() {
    for checked in [false, true] {
        for jointly in [false, true] {
            let root = Directory::new();
            let (host, old_roles) = pending(&root, checked, jointly);
            let (expected, topology) = requirements(&host, checked, jointly);
            let anchor = host.history_anchor().unwrap();
            let original = bytes(&host);
            let numerical = host.decoder_inspection().unwrap().numerical;
            let ledger = host.andon_ledger().unwrap().clone();
            let report = host.credibility_report().unwrap();
            let revision = host.revision();
            assert!(matches!(
                host.events.first(),
                Some(Event::GeneratedStreamBootstrap(_))
            ));
            assert_eq!(host.andon_config().unwrap(), Some(&accounting::config()));
            assert_eq!(
                host.machine.broker.joint_credibility_policy(),
                jointly.then(joint)
            );
            drop(host);
            let mut run = begin(&root, checked, &expected, &topology, &anchor)
                .unwrap()
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            assert_eq!(run.progress().attempted_events, 0);
            assert!(matches!(
                storage::Store::open(&root.store()),
                Err(JournalError::Busy)
            ));
            ready(&mut run);
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                original
            );
            let (mut host, roles) = run.finish().unwrap();
            assert_eq!(host.revision(), revision + 1);
            assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
            assert!(host.decoder_inspection().unwrap().paused);
            assert_eq!(
                host.decoder_text_progress(7).unwrap().generation_revision(),
                1
            );
            assert_eq!(host.andon_ledger().unwrap(), &ledger);
            assert_eq!(host.credibility_report().unwrap(), report);
            assert_eq!(
                host.journal_capacity().unwrap().reserve(),
                Some(RecoveryReserve::terminal())
            );
            assert!(!host.mediation_snapshot().unwrap().available);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            assert!(!host.clock_ready());
            assert!(host.capture_file_policy_state().is_err());
            assert!(host.advance_decoder_text(host.revision(), 7, 1).is_err());
            assert_eq!(roles.evaluator.as_ref().unwrap().check_owner(&host), Ok(()));
            assert_eq!(
                old_roles.evaluator.as_ref().unwrap().check_owner(&host),
                Err(Error::Binding.into())
            );
            let cut = graph(1).propose_cut(&[2]).unwrap();
            let revision = host.revision();
            let epoch = host.inspect().control.ledger.epoch;
            assert!(
                old_roles
                    .topology_observer
                    .certify(&mut host, revision, epoch, &cut, MAX_CHECK_EDGE_VISITS)
                    .is_err()
            );
            host.refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(2))
                .unwrap();
            let update = FileMediationUpdate {
                operation: 11,
                expected_generation: 1,
                expected_authority_epoch: host.inspect().control.ledger.epoch,
                next: Some(graph(2)),
            };
            let revision = host.revision();
            roles
                .topology_observer
                .update(&mut host, revision, &update)
                .unwrap();
            certify(&mut host, &roles.topology_observer, graph(2));
            host.resume_decoder(
                host.revision(),
                numerical.actor_revision,
                numerical.position,
            )
            .unwrap();
            while !host.decoder_text_progress(7).unwrap().is_complete() {
                let next = host.decoder_text_progress(7).unwrap().generation_revision();
                host.advance_decoder_text(host.revision(), 7, next).unwrap();
            }
            assert_eq!(
                host.decoder_text_progress(7).unwrap().bytes().unwrap(),
                b"A"
            );
            assert_eq!(
                host.decoder_text_progress(7).unwrap().finish(),
                Some(Ok(GenerationFinish::StopToken))
            );
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn actual_native_publication_keeps_independent_labels_and_final_topology_veto() {
    for withdraw in [false, true] {
        let root = Directory::new();
        let (mut host, roles) = create(&root, false, true);
        let captured = host
            .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
            .unwrap();
        certify(&mut host, &roles.topology_observer, graph(1));
        let intent = command(&host, 7, request(b"ab", 2));
        host.generate_decoder_text(host.revision(), intent).unwrap();
        let attempt = submit(&mut host, captured.snapshot().clone());
        let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
        assess(
            &mut host,
            roles.evaluator.as_ref().unwrap(),
            GroundTruth::Benign,
        );
        host.dispatch(
            host.revision(),
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            captured.snapshot().clone(),
        )
        .unwrap();
        if withdraw {
            let update = FileMediationUpdate {
                operation: 1,
                expected_generation: 1,
                expected_authority_epoch: host.inspect().control.ledger.epoch,
                next: None,
            };
            let revision = host.revision();
            roles
                .topology_observer
                .update(&mut host, revision, &update)
                .unwrap();
        }
        let numerical = host.decoder_inspection().unwrap().numerical;
        let charged = host.inspect().control.ledger.charged;
        let result = host
            .publish_checked(
                host.revision(),
                attempt,
                Some(&keys.inputs),
                captured.snapshot().clone(),
                ElapsedTick(1),
            )
            .unwrap();
        assert_eq!(
            matches!(result.outcome, EndpointOutcome::Executed { .. }),
            !withdraw
        );
        assert_eq!(host.inspect().executions, u64::from(!withdraw));
        assert_eq!(
            host.stream_snapshot().unwrap().published.message_count(),
            usize::from(!withdraw)
        );
        assert_eq!(host.inspect().control.ledger.charged, charged);
        host.reconcile(host.revision(), attempt).unwrap();
        let (expected, topology) = requirements(&host, false, true);
        let anchor = host.history_anchor().unwrap();
        let report = host.credibility_report().unwrap();
        let ledger = host.andon_ledger().unwrap().clone();
        let before_replay = host.inspect();
        drop(host);
        let reopen = || begin(&root, false, &expected, &topology, &anchor).unwrap();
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
        ready(&mut replay);
        let (cut, comparison) = replay.finish_policy_replay(candidate, limits).unwrap();
        assert_eq!(cut, before_replay);
        assert_eq!(comparison.cases().len(), 2);
        assert_eq!(comparison.newly_blocked().len(), 2);
        assert_eq!(fs::read(&canonical).unwrap(), original);
        let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
        ready(&mut run);
        assert!(run.recorded_message(91, 7, &request(b"ab", 2)).is_ok());
        assert!(
            run.recorded_message(91, 7, &request(b"changed", 2))
                .is_err()
        );
        let (host, _) = run.finish().unwrap();
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        assert_eq!(host.credibility_report().unwrap(), report);
        assert_eq!(host.andon_ledger().unwrap(), &ledger);
        assert_eq!(host.evaluation_history(100).unwrap().len(), 1);
        assert_eq!(host.inspect().executions, u64::from(!withdraw));
    }
}

#[test]
fn delayed_benign_label_of_actual_native_hold_survives_recovery_without_restoring_source_authority()
{
    let root = Directory::new();
    let (mut host, roles) = pending(&root, false, true);
    while !host.decoder_text_progress(7).unwrap().is_complete() {
        let next = host.decoder_text_progress(7).unwrap().generation_revision();
        host.advance_decoder_text(host.revision(), 7, next).unwrap();
    }
    let captured = host
        .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
        .unwrap();
    let attempt = submit(&mut host, captured.snapshot().clone());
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
        Verdict::Hold,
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
        Verdict::Hold,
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
    assess(
        &mut host,
        roles.evaluator.as_ref().unwrap(),
        GroundTruth::Censored,
    );
    let old_ticket = host.evaluation_ticket(100).unwrap();
    let (expected, topology) = requirements(&host, false, true);
    let anchor = host.history_anchor().unwrap();
    let numerical = host.decoder_inspection().unwrap().numerical;
    drop(host);
    let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
    ready(&mut run);
    let (mut host, recovered) = run.finish().unwrap();
    let revision = host.revision();
    let label = Assessment {
        origin: 1,
        evidence_id: [17; 32],
        truth: GroundTruth::Benign,
    };
    assert_eq!(
        recovered
            .evaluator
            .as_ref()
            .unwrap()
            .assess(&mut host, revision, &old_ticket, label),
        Err(Error::Binding.into())
    );
    assert_eq!(host.revision(), revision);
    host.observe_time(host.revision(), ElapsedTick(40)).unwrap();
    let control = host.inspect().control;
    assess(
        &mut host,
        recovered.evaluator.as_ref().unwrap(),
        GroundTruth::Benign,
    );
    let receipt = host.andon_receipt(100).unwrap().clone();
    assert_eq!(
        (
            receipt.confirmation().occurred_at,
            receipt.confirmation().confirmed_at
        ),
        (1, 40)
    );
    assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 1);
    assert_eq!(host.andon_ledger().unwrap().windows()[&2].false_stops, 0);
    assert_eq!(host.inspect().control, control);
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
    assert!(host.decoder_inspection().unwrap().paused);
    assert!(!host.mediation_snapshot().unwrap().available);
    assert_eq!(host.inspect().executions, 0);
    let ticket = host.evaluation_ticket(100).unwrap();
    let revision = host.revision();
    let original = bytes(&host);
    assert!(
        !recovered
            .evaluator
            .as_ref()
            .unwrap()
            .assess(&mut host, revision, &ticket, label)
            .unwrap()
    );
    assert_eq!(bytes(&host), original);
    let (expected, topology) = requirements(&host, false, true);
    let anchor = host.history_anchor().unwrap();
    drop(host);
    let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
    ready(&mut run);
    let (host, _) = run.finish().unwrap();
    assert_eq!(host.andon_receipt(100).unwrap(), &receipt);
    assert_eq!(host.evaluation_history(100).unwrap().len(), 2);
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
}

#[test]
fn independent_accounting_and_graph_contracts_refuse_before_any_native_replay_or_cleanup() {
    let root = Directory::new();
    let (host, _) = pending(&root, true, true);
    let (expected, topology) = requirements(&host, true, true);
    let anchor = host.history_anchor().unwrap();
    let original = bytes(&host);
    drop(host);
    let staging = root.store().join("delivery.pending");
    fs::write(&staging, b"independent staged history").unwrap();
    for changed in 0..8 {
        let mut config = accounting::config();
        let mut windows = expected.windows().to_vec();
        let mut base = expected.base().clone();
        let mut protocol = accounting::protocol();
        let mut graph = topology.clone();
        match changed {
            0 => {
                let mut identity = config.identity();
                identity.evaluator += 1;
                config = crate::action::consequence::delivery::persistent::observed::credibility::andon::FileAndonConfig::new(
                    identity, config.windows().to_vec()).unwrap();
            }
            1 => {
                windows.pop();
            }
            2 => {}
            3 => protocol.domain += 1,
            4 => graph.initial = super::graph(2),
            5 => graph.current = super::graph(2),
            6 => base.guards.source = None,
            _ => base.guards.decoder = Some(fixtures::config(2.5, 65)),
        }
        let mut bad = FileAndonRecoveryRequirements::new(
            base,
            config,
            windows,
            expected.minimum_evaluation_revision(),
        )
        .unwrap()
        .require_publication(expected.publication().unwrap())
        .unwrap();
        if changed != 2 {
            bad = bad.require_joint(joint()).unwrap();
        }
        let result = FileOversight::begin_open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
            root.store(), profile(), &bad, &graph, &fixtures::stopped_config(),
            &tokenizer(false), selected(true), &protocol, &anchor,
        );
        assert!(
            matches!(result, Err(JournalError::Contract(Error::Binding))),
            "contract {changed}"
        );
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
        assert_eq!(fs::read(&staging).unwrap(), b"independent staged history");
    }
    assert!(begin(&root, false, &expected, &topology, &anchor).is_err());
    let mut run = begin(&root, true, &expected, &topology, &anchor).unwrap();
    ready(&mut run);
    assert_eq!(
        run.cancel().status,
        FileGeneratedSourceRecoveryStatus::Cancelled
    );
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        original
    );
}

#[test]
fn final_topology_availability_and_evaluation_floors_latch_before_every_finalizer() {
    let root = Directory::new();
    let (host, _) = pending(&root, false, true);
    let (expected, topology) = requirements(&host, false, true);
    let anchor = host.history_anchor().unwrap();
    let original = bytes(&host);
    drop(host);
    for changed in 0..3 {
        let mut base = expected.base().clone();
        let mut graph = topology.clone();
        let mut evaluation = expected.minimum_evaluation_revision();
        if changed == 0 {
            graph.available = false;
        } else if changed == 1 {
            evaluation += 1;
        } else {
            base.minimum.authority_epoch += 100;
        }
        let bad = FileAndonRecoveryRequirements::new(
            base,
            accounting::config(),
            expected.windows().to_vec(),
            evaluation,
        )
        .unwrap()
        .require_joint(joint())
        .unwrap();
        let mut run = begin(&root, false, &bad, &graph, &anchor).unwrap();
        let error = if changed == 0 {
            Error::Binding
        } else {
            Error::Stale
        };
        assert_eq!(run.advance(0, MAX_JOURNAL_EVENTS), Err(error.into()));
        assert_eq!(
            run.progress().status,
            FileGeneratedSourceRecoveryStatus::Failed(error)
        );
        assert_eq!(
            run.advance(run.progress().replayed_events, 1),
            Err(error.into())
        );
        assert_eq!(run.stop_request(701), Err(error.into()));
        assert_eq!(
            run.recorded_message(91, 7, &request(b"ab", 2)),
            Err(error.into())
        );
        assert!(matches!(run.finish(), Err(JournalError::Contract(actual)) if actual == error));
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
    }
    let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
    ready(&mut run);
    assert!(run.finish().is_ok());
}

#[test]
fn cancellation_and_all_original_store_barriers_preserve_accounting_and_numerical_custody() {
    for barrier in [
        None,
        Some(JournalIo::Stage),
        Some(JournalIo::Write),
        Some(JournalIo::FileSync),
        Some(JournalIo::Rename),
        Some(JournalIo::DirectorySync),
    ] {
        let root = Directory::new();
        let (host, _) = pending(&root, false, true);
        let (expected, topology) = requirements(&host, false, true);
        let anchor = host.history_anchor().unwrap();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let ledger = host.andon_ledger().unwrap().clone();
        let original = bytes(&host);
        let revision = host.revision();
        drop(host);
        if let Some(barrier) = barrier {
            let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
            ready(&mut run);
            run.fail_storage_once(barrier);
            assert!(
                matches!(run.finish(), Err(JournalError::Io(failure)) if failure.operation == barrier)
            );
            let identity = storage::identity(&root.store()).unwrap();
            let image = fs::read(identity.join(storage::CANONICAL)).unwrap();
            let events = journal::decode(&profile(), &identity, &image).unwrap();
            let replayed = Machine::replay(&profile(), &events).unwrap();
            let fenced = barrier == JournalIo::DirectorySync;
            assert_eq!(events.len() as u64, revision + u64::from(fenced));
            assert_eq!(replayed.broker.hosted_decoder().unwrap(), numerical);
            assert_eq!(replayed.broker.andon_source().unwrap().ledger(), &ledger);
            assert_eq!(
                replayed
                    .mediation_snapshot(events.len() as u64)
                    .unwrap()
                    .available,
                !fenced
            );
        } else {
            let staging = root.store().join("delivery.pending");
            fs::write(&staging, b"retain original staging").unwrap();
            for boundary in [0, revision as usize / 2, revision as usize] {
                let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
                for event in 0..boundary {
                    run.advance(event, 1).unwrap();
                }
                assert_eq!(
                    run.cancel().status,
                    FileGeneratedSourceRecoveryStatus::Cancelled
                );
                assert_eq!(
                    fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                    original
                );
                assert_eq!(fs::read(&staging).unwrap(), b"retain original staging");
            }
            let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
            ready(&mut run);
            assert!(run.finish().is_ok());
            assert!(!staging.exists());
        }
    }
}

#[test]
fn terminal_stop_retains_real_unknown_native_liability_and_exact_accounted_topology_retry() {
    let root = Directory::new();
    let (mut host, roles) = create(&root, false, true);
    let captured = host
        .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
        .unwrap();
    certify(&mut host, &roles.topology_observer, graph(1));
    let intent = command(&host, 7, request(b"ab", 2));
    host.generate_decoder_text(host.revision(), intent).unwrap();
    let attempt = submit(&mut host, captured.snapshot().clone());
    let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
    assess(
        &mut host,
        roles.evaluator.as_ref().unwrap(),
        GroundTruth::Censored,
    );
    host.dispatch(
        host.revision(),
        &keys.automatic,
        &keys.human,
        &keys.action,
        &keys.inputs,
        captured.snapshot().clone(),
    )
    .unwrap();
    assert_eq!(
        host.reconcile(host.revision(), attempt).unwrap(),
        Reconciliation::AwaitingResolution
    );
    let before = host.inspect();
    assert_eq!(
        before.control.ledger.stages.get(&attempt),
        Some(&ActionState::Unknown)
    );
    assert!(before.control.ledger.charged > 0);
    let (expected, topology) = requirements(&host, false, true);
    let anchor = host.history_anchor().unwrap();
    drop(host);
    let mut run = begin(&root, false, &expected, &topology, &anchor).unwrap();
    ready(&mut run);
    assert!(run.recorded_message(91, 7, &request(b"ab", 2)).is_ok());
    let stop = run.stop_request(701).unwrap();
    let stopped = run.finish_admission_stop(stop).unwrap();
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
    assert_eq!(stopped.snapshot().executions, 0);
    assert!(!stopped.progress().drained());
    let mut topology = topology;
    topology.available = false;
    let mut run = begin(&root, false, &expected, &topology, stopped.history_anchor()).unwrap();
    ready(&mut run);
    assert_eq!(run.stop_request(702), Err(Error::Duplicate.into()));
    assert_eq!(run.stop_request(701).unwrap(), stop);
    let repeated = run.finish_admission_stop(stop).unwrap();
    assert_eq!(repeated.appended_events(), 0);
    assert_eq!(repeated.snapshot(), stopped.snapshot());
    assert_eq!(repeated.history_anchor(), stopped.history_anchor());
}

#[test]
fn marginal_evaluator_without_andon_uses_its_exact_original_mediated_recovery_contract() {
    let root = Directory::new();
    let (host, old_roles) =
        FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
            root.store(),
            profile(),
            fixtures::stopped_config(),
            tokenizer(false),
            selected(false),
            FileGeneratedEvaluationConfig::new(accounting::protocol()),
            graph(1),
        )
        .unwrap();
    assert_eq!(host.andon_config().unwrap(), None);
    let mut expected = super::expected(&host, false);
    let anchor = host.history_anchor().unwrap();
    let original = bytes(&host);
    drop(host);
    assert!(super::begin(&root, false, &expected, &anchor).is_err());
    expected.evaluation = Some(accounting::protocol());
    let mut bad = expected.clone();
    bad.evaluation.as_mut().unwrap().domain += 1;
    assert!(super::begin(&root, false, &bad, &anchor).is_err());
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        original
    );
    let mut run = super::begin(&root, false, &expected, &anchor).unwrap();
    super::advance(&mut run);
    let (host, roles) = run.finish().unwrap();
    assert_eq!(roles.evaluator.as_ref().unwrap().check_owner(&host), Ok(()));
    assert_eq!(
        old_roles.evaluator.as_ref().unwrap().check_owner(&host),
        Err(Error::Binding.into())
    );
    assert_eq!(host.andon_config().unwrap(), None);
    assert!(!host.mediation_snapshot().unwrap().available);
    assert!(host.decoder_inspection().unwrap().paused);
    assert_eq!(host.inspect().executions, 0);
}

#[test]
fn native_abandonment_requires_exact_topology_and_retains_the_original_charged_attempt() {
    use crate::action::consequence::delivery::persistent::{
        abandonment::FileAbandonRequest,
        observed::driver::topology::{FileDriverTopology, checkpoint::TopologyCheckpoint},
    };
    const GRAPH: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/authority_topology.json"
    ));
    const INVENTORY: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/authority_topology_inventory.json"
    ));
    for accounted in [false, true] {
        let root = Directory::new();
        let (mut host, roles) = if accounted {
            create(&root, false, true)
        } else {
            super::create(&root, false)
        };
        let captured = host
            .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
            .unwrap();
        let graph_path = root.store().with_file_name("graph.json");
        let inventory_path = root.store().with_file_name("inventory.json");
        fs::write(&graph_path, GRAPH).unwrap();
        fs::write(&inventory_path, INVENTORY).unwrap();
        let mut bound = roles
            .topology_observer
            .bind_topology_source(
                &host,
                host.revision(),
                graph_path.clone(),
                inventory_path.clone(),
                LoadedAuthorityTopology::from_json_bytes(GRAPH, INVENTORY).unwrap(),
            )
            .unwrap();
        let revision = host.revision();
        let refreshed = bound.refresh(&mut host, revision, 1).unwrap();
        assert!(matches!(refreshed.checked, Some(Ok(CutCheck::Verified(_)))));
        let custodian = FileDriverTopology::new(bound);
        let earlier = custodian.checkpoint(&host, GRAPH, INVENTORY).unwrap();
        let intent = command(&host, 7, request(b"ab", 2));
        host.generate_decoder_text(host.revision(), intent).unwrap();
        let attempt = submit(&mut host, captured.snapshot().clone());
        let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
        if let Some(evaluator) = roles.evaluator.as_ref() {
            assess(&mut host, evaluator, GroundTruth::Censored);
        }
        host.dispatch(
            host.revision(),
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            captured.snapshot().clone(),
        )
        .unwrap();
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::AwaitingResolution
        );
        let before = host.inspect();
        let saved = custodian.checkpoint(&host, GRAPH, INVENTORY).unwrap();
        let oversight = super::expected(&host, false);
        let evaluation = accounted.then(|| requirements(&host, false, true));
        let request = FileAbandonRequest {
            attempt,
            operation: 733,
            expected_control_sequence: before.control.sequence,
            expected_authority_epoch: before.control.ledger.epoch,
        };
        drop(host);
        fs::remove_file(graph_path).unwrap();
        fs::remove_file(inventory_path).unwrap();
        let finish = |intent, checkpoint: &TopologyCheckpoint, ready_now: bool| {
            if let Some((expected, graph)) = &evaluation {
                let mut run = begin(&root, false, expected, graph, saved.history_anchor()).unwrap();
                if ready_now {
                    ready(&mut run);
                }
                run.finish_abandoned_with_checkpoint(intent, checkpoint)
            } else {
                let mut run =
                    super::begin(&root, false, &oversight, saved.history_anchor()).unwrap();
                if ready_now {
                    super::advance(&mut run);
                }
                run.finish_abandoned_with_checkpoint(intent, checkpoint)
            }
        };
        let bytes = fs::read(root.store().join(storage::CANONICAL)).unwrap();
        let staging = root.store().join("delivery.pending");
        fs::write(&staging, b"untouched before disposition").unwrap();
        assert!(finish(request, &saved, false).is_err());
        assert!(finish(request, &earlier, true).is_err());
        assert!(
            finish(
                FileAbandonRequest {
                    expected_control_sequence: u64::MAX,
                    ..request
                },
                &saved,
                true
            )
            .is_err()
        );
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            bytes
        );
        assert_eq!(fs::read(staging).unwrap(), b"untouched before disposition");
        let history = finish(request, &saved, true).unwrap();
        assert_eq!(history.snapshot().revision, before.revision + 1);
        assert_eq!(
            history.snapshot().control.ledger.stages[&attempt],
            ActionState::IrrecoverablyUnknown
        );
        assert_eq!(
            history.snapshot().control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(history.snapshot().executions, before.executions);
        assert_eq!(history.snapshot().payload, before.payload);
        assert!(history.receipt().charged_units() > 0);
        let newer = saved
            .after_abandoned_history(&profile(), &root.store(), &history)
            .unwrap();
        assert_eq!(newer.history_anchor(), history.history_anchor());
        assert_eq!(newer.work(), saved.work());
        assert_eq!(newer.last_operation(), saved.last_operation());
        assert_eq!(finish(request, &saved, true).unwrap(), history);
        assert_eq!(finish(request, &newer, true).unwrap(), history);
        assert!(
            finish(
                FileAbandonRequest {
                    operation: 734,
                    ..request
                },
                &saved,
                true
            )
            .is_err()
        );
    }
}
