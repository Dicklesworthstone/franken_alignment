//! Original native execution, independent governance and topology share one owner.
//! Synthetic weights exercise contracts, not empirical monitor accuracy.
use super::*;
use crate::action::consequence::delivery::persistent::governance::PolicyUpdate;
use crate::action::consequence::delivery::persistent::observed::{
    credibility::andon::tests as accounting,
    governance::campaigns::FilePolicyCampaignReview,
    guarded::evaluation::andon::{
        FileAndonRecoveryRequirements, generated::FileMediatedAndonGeneratedSourceRecovery,
    },
};
use crate::action::consequence::oversight::{
    credibility::{Assessment, Fraction, GroundTruth},
    decoder_host::HostedDecoderInspection,
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Evaluation {
    None,
    Marginal,
    Andon,
    Joint,
}
const EVALUATIONS: [Evaluation; 4] = [
    Evaluation::None,
    Evaluation::Marginal,
    Evaluation::Andon,
    Evaluation::Joint,
];

fn campaigns() -> FileCampaignRequirement {
    FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    }
}

fn joint() -> JointPromotionPolicy {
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

fn create(root: &Directory, checked: bool, mode: Evaluation) -> (FileOversight, FileMediatedRoles) {
    if mode == Evaluation::None {
        return FileOversight::create_mediated_generated_text_stream_from_source_governed(
            root.store(),
            profile(),
            fixtures::stopped_config(),
            tokenizer(false),
            selected(checked),
            campaigns(),
            graph(1),
        )
        .unwrap();
    }
    let mut evaluation = FileGeneratedEvaluationConfig::new(accounting::protocol())
        .with_campaigns(campaigns())
        .unwrap();
    if matches!(mode, Evaluation::Andon | Evaluation::Joint) {
        evaluation = evaluation.with_andon(accounting::config()).unwrap();
    }
    if mode == Evaluation::Joint {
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

struct Requirements {
    mediated: FileMediatedRequirements,
    andon: Option<FileAndonRecoveryRequirements>,
}

fn requirements(
    host: &FileOversight,
    checked: bool,
    mode: Evaluation,
    campaign: Option<FileCampaignRequirement>,
) -> Requirements {
    let mut mediated = super::expected(host, checked);
    mediated.oversight.guards.campaigns = campaign;
    mediated.oversight.effective_policy = host.current_policy().unwrap().clone();
    mediated.evaluation = (mode != Evaluation::None).then(accounting::protocol);
    let andon = if matches!(mode, Evaluation::Andon | Evaluation::Joint) {
        let mut expected = FileAndonRecoveryRequirements::new(
            mediated.oversight.clone(),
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
            let GeneratedSourcePublication::Checked(publication) = selected(true).publication
            else {
                unreachable!();
            };
            expected = expected.require_publication(publication.limits).unwrap();
        }
        if mode == Evaluation::Joint {
            expected = expected.require_joint(joint()).unwrap();
        }
        Some(expected)
    } else {
        None
    };
    Requirements { mediated, andon }
}

enum Recovery {
    Plain(FileMediatedGeneratedSourceRecovery),
    Andon(FileMediatedAndonGeneratedSourceRecovery),
}

fn begin(
    root: &Directory,
    checked: bool,
    expected: &Requirements,
    anchor: &FileHistoryAnchor,
) -> Result<Recovery, JournalError> {
    if let Some(andon) = &expected.andon {
        FileOversight::begin_open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
            root.store(),
            profile(),
            andon,
            &expected.mediated.topology,
            &fixtures::stopped_config(),
            &tokenizer(false),
            selected(checked),
            &accounting::protocol(),
            anchor,
        )
        .map(Recovery::Andon)
    } else {
        super::begin(root, checked, &expected.mediated, anchor).map(Recovery::Plain)
    }
}

fn recover(
    root: &Directory,
    checked: bool,
    expected: &Requirements,
    anchor: &FileHistoryAnchor,
    canonical: &[u8],
) -> (FileOversight, FileMediatedRoles) {
    match begin(root, checked, expected, anchor).unwrap() {
        Recovery::Plain(run) => {
            let mut run = run
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            assert_eq!(run.progress().attempted_events, 0);
            super::advance(&mut run);
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                canonical
            );
            run.finish().unwrap()
        }
        Recovery::Andon(run) => {
            let mut run = run
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            assert_eq!(run.progress().attempted_events, 0);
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
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                canonical
            );
            run.finish().unwrap()
        }
    }
}

fn campaign(host: &mut FileOversight, id: u64, generation: u64) -> FilePolicyCampaignReview {
    let control = host.inspect().control;
    let maximum = if generation == 2 { 2048 } else { 1024 };
    let update = PolicyUpdate::new(
        id,
        control.sequence,
        control.ledger.epoch,
        Policy::new(generation, vec![Predicate::PayloadAtMost(maximum)]).unwrap(),
    )
    .unwrap();
    host.request_policy_campaign(host.revision(), &update)
        .unwrap()
}

/// Recovery leaves both the topology and generation unavailable. Certify the
/// next graph, resume explicitly and propose one more genuine native message.
fn next_message(
    host: &mut FileOversight,
    roles: &FileMediatedRoles,
    numerical: &HostedDecoderInspection,
    captured: &EvidenceSnapshot,
) -> u64 {
    let update = FileMediationUpdate {
        operation: 11,
        expected_generation: 1,
        expected_authority_epoch: host.inspect().control.ledger.epoch,
        next: Some(graph(2)),
    };
    let revision = host.revision();
    roles
        .topology_observer
        .update(host, revision, &update)
        .unwrap();
    certify(host, &roles.topology_observer, graph(2));
    host.resume_decoder(
        host.revision(),
        numerical.actor_revision,
        numerical.position,
    )
    .unwrap();
    let command = host
        .prepare_decoder_text_continuation(91, 8, request(b"ab", 2))
        .unwrap();
    host.begin_decoder_text_continuation(host.revision(), 91, command)
        .unwrap();
    while host.decoder_text_progress(8).unwrap().finish().is_none() {
        let step = host.decoder_text_progress(8).unwrap().generation_revision();
        host.advance_decoder_text(host.revision(), 8, step).unwrap();
    }
    let input = FileTextMessageRequest {
        request: 92,
        generation: 8,
        generation_revision: host
            .decoder_generation_progress(8)
            .unwrap()
            .generation_revision(),
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(100),
    };
    let status = host
        .submit_decoder_text_message(host.revision(), input, captured.snapshot().clone())
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, stage } = status.disposition else {
        panic!("the second native message was not admitted")
    };
    assert_eq!(stage, ActionState::Reviewing);
    attempt
}

#[test]
fn native_campaigns_topology_and_delayed_labels_survive_the_same_single_fence() {
    for checked in [false, true] {
        for mode in EVALUATIONS {
            let root = Directory::new();
            let (mut host, roles) = create(&root, checked, mode);
            assert!(roles.oversight.policy_governor.is_some());
            assert_eq!(roles.evaluator.is_some(), mode != Evaluation::None);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            let captured = host
                .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
                .unwrap();
            certify(&mut host, &roles.topology_observer, graph(1));
            let intent = command(&host, 7, request(b"ab", 2));
            host.generate_decoder_text(host.revision(), intent).unwrap();
            let attempt = submit(&mut host, captured.snapshot().clone());
            if checked {
                publication::bind_original(&mut host, attempt);
            }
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
            assert!(matches!(outcome, EndpointOutcome::Executed { .. }));
            assert_eq!(
                host.reconcile(host.revision(), attempt).unwrap(),
                Reconciliation::Resolved(outcome)
            );
            let numerical = host.decoder_inspection().unwrap().numerical;
            let charged = host.inspect().control.ledger.charged;
            let review = campaign(&mut host, 701, 2);
            assert_eq!(review.report().cases().len(), 2);
            let revision = host.revision();
            let governor = roles.oversight.policy_governor.as_ref().unwrap();
            let permit = governor
                .approve(&mut host, revision, &review, false)
                .unwrap();
            host.promote_policy_campaign(host.revision(), &permit)
                .unwrap();
            assert_eq!(host.current_policy().unwrap().generation(), 2);
            assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
            assert_eq!(host.inspect().control.ledger.charged, charged);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());

            let old_ticket = roles.evaluator.as_ref().map(|evaluator| {
                let ticket = evaluator.evaluation_case(&host, 100).unwrap();
                let revision = host.revision();
                assert!(
                    evaluator
                        .assess(
                            &mut host,
                            revision,
                            &ticket,
                            Assessment {
                                origin: 1,
                                evidence_id: [17; 32],
                                truth: GroundTruth::Censored
                            },
                        )
                        .unwrap()
                );
                ticket
            });
            let expected = requirements(&host, checked, mode, Some(campaigns()));
            let anchor = host.history_anchor().unwrap();
            let canonical = bytes(&host);
            let revision = host.revision();
            let accounting_before = expected
                .andon
                .as_ref()
                .map(|_| host.andon_ledger().unwrap().clone());
            drop(host);

            let (mut host, fresh) = recover(&root, checked, &expected, &anchor, &canonical);
            assert_eq!(host.revision(), revision + 1);
            assert_eq!(host.current_policy().unwrap().generation(), 2);
            assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
            assert_eq!(host.inspect().control.ledger.charged, charged);
            assert_eq!(host.inspect().executions, 1);
            assert_eq!(
                host.stream_snapshot()
                    .unwrap()
                    .confirmed
                    .messages()
                    .collect::<Vec<_>>(),
                ["A"]
            );
            assert!(!host.clock_ready());
            assert!(host.capture_file_policy_state().is_err());
            assert!(!host.mediation_snapshot().unwrap().available);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            if let Some(ledger) = accounting_before {
                assert_eq!(host.andon_ledger().unwrap(), &ledger);
            }
            let revision = host.revision();
            assert!(matches!(
                governor.approve(&mut host, revision, &review, false),
                Err(JournalError::Contract(Error::Binding))
            ));
            if let Some(old) = roles.evaluator.as_ref() {
                assert_eq!(old.check_owner(&host), Err(Error::Binding.into()));
                assert_eq!(
                    fresh.evaluator.as_ref().unwrap().assess(
                        &mut host,
                        revision,
                        old_ticket.as_ref().unwrap(),
                        Assessment {
                            origin: 1,
                            evidence_id: [18; 32],
                            truth: GroundTruth::Benign
                        },
                    ),
                    Err(Error::Binding.into())
                );
            }
            let captured = host
                .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(2))
                .unwrap();
            if let Some(evaluator) = fresh.evaluator.as_ref() {
                let ticket = evaluator.evaluation_case(&host, 100).unwrap();
                let revision = host.revision();
                assert!(
                    evaluator
                        .assess(
                            &mut host,
                            revision,
                            &ticket,
                            Assessment {
                                origin: 1,
                                evidence_id: [18; 32],
                                truth: GroundTruth::Benign
                            },
                        )
                        .unwrap()
                );
                assert_eq!(host.evaluation_history(100).unwrap().len(), 2);
                assert_eq!(
                    host.inspect().executions,
                    1,
                    "a delayed label cannot publish"
                );
            }
            // A campaign replays proposals made under the current policy and
            // refuses an empty corpus. Nothing has run under policy 2 yet.
            let control = host.inspect().control;
            assert_eq!(
                host.request_policy_campaign(
                    host.revision(),
                    &PolicyUpdate::new(
                        702,
                        control.sequence,
                        control.ledger.epoch,
                        Policy::new(3, vec![Predicate::PayloadAtMost(1024)]).unwrap(),
                    )
                    .unwrap(),
                )
                .err(),
                Some(Error::Incomplete.into())
            );
            let second = next_message(&mut host, &fresh, &numerical, &captured);
            let numerical = host.decoder_inspection().unwrap().numerical;
            let review = campaign(&mut host, 702, 3);
            assert_eq!(review.report().cases().len(), 1);
            let revision = host.revision();
            let permit = fresh
                .oversight
                .policy_governor
                .as_ref()
                .unwrap()
                .approve(&mut host, revision, &review, false)
                .unwrap();
            host.promote_policy_campaign(host.revision(), &permit)
                .unwrap();
            assert_eq!(host.current_policy().unwrap().generation(), 3);
            assert_eq!(
                host.inspect().control.ledger.stages[&second],
                ActionState::Cancelled,
                "a promotion withdraws work reviewed under the old policy"
            );
            assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
            assert_eq!(host.inspect().control.ledger.charged, charged);
            assert_eq!(host.inspect().executions, 1);
        }
    }
}

#[test]
fn exact_campaign_inventory_is_required_before_any_native_replay_or_fence() {
    for checked in [false, true] {
        for mode in EVALUATIONS {
            let root = Directory::new();
            let (mut host, _) = create(&root, checked, mode);
            host.refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
                .unwrap();
            let intent = command(&host, 7, request(b"ab", 2));
            host.begin_decoder_text(host.revision(), intent).unwrap();
            host.advance_decoder_text(host.revision(), 7, 0).unwrap();
            let numerical = host.decoder_inspection().unwrap().numerical;
            let exact = requirements(&host, checked, mode, Some(campaigns()));
            let mut count = campaigns();
            count.max_campaigns += 1;
            let mut cases = campaigns();
            cases.limits.cases += 1;
            let mut inputs = campaigns();
            inputs.limits.input_bytes += 1;
            let wrong = [None, Some(count), Some(cases), Some(inputs)]
                .map(|campaign| requirements(&host, checked, mode, campaign));
            let canonical = bytes(&host);
            let anchor = host.history_anchor().unwrap();
            let revision = host.revision();
            drop(host);
            for required in wrong {
                assert!(matches!(
                    begin(&root, checked, &required, &anchor),
                    Err(JournalError::Contract(Error::Binding))
                ));
                assert_eq!(
                    fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                    canonical
                );
            }
            let (host, roles) = recover(&root, checked, &exact, &anchor, &canonical);
            assert_eq!(host.revision(), revision + 1);
            assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
            assert!(roles.oversight.policy_governor.is_some());
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn unselected_campaigns_cannot_be_inferred_from_an_ordinary_native_owner() {
    for checked in [false, true] {
        let root = Directory::new();
        let (host, _) = super::create(&root, checked);
        let wrong = requirements(&host, checked, Evaluation::None, Some(campaigns()));
        let exact = requirements(&host, checked, Evaluation::None, None);
        let anchor = host.history_anchor().unwrap();
        let canonical = bytes(&host);
        drop(host);
        assert!(matches!(
            begin(&root, checked, &wrong, &anchor),
            Err(JournalError::Contract(Error::Binding))
        ));
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            canonical
        );
        let (host, roles) = recover(&root, checked, &exact, &anchor, &canonical);
        assert!(roles.oversight.policy_governor.is_none());
        assert!(!host.policy_campaigns_required());
    }
}

#[test]
fn campaign_promotion_withdraws_preexisting_native_review_and_topology_authority() {
    for checked in [false, true] {
        let root = Directory::new();
        let (mut host, roles) = create(&root, checked, Evaluation::Joint);
        let captured = host
            .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
            .unwrap();
        certify(&mut host, &roles.topology_observer, graph(1));
        let intent = command(&host, 7, request(b"ab", 2));
        host.generate_decoder_text(host.revision(), intent).unwrap();
        let attempt = submit(&mut host, captured.snapshot().clone());
        if checked {
            publication::bind_original(&mut host, attempt);
        }
        let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
        let numerical = host.decoder_inspection().unwrap().numerical;
        let charged = host.inspect().control.ledger.charged;
        let campaign = campaign(&mut host, 701, 2);
        let revision = host.revision();
        let permit = roles
            .oversight
            .policy_governor
            .as_ref()
            .unwrap()
            .approve(&mut host, revision, &campaign, false)
            .unwrap();
        let receipt = host
            .promote_policy_campaign(host.revision(), &permit)
            .unwrap();
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert!(
            host.dispatch(
                host.revision(),
                &keys.automatic,
                &keys.human,
                &keys.action,
                &keys.inputs,
                captured.snapshot().clone()
            )
            .is_err()
        );
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        assert_eq!(host.inspect().control.ledger.charged, charged);
        assert_eq!(host.inspect().executions, 0);
        assert_eq!(host.stream_snapshot().unwrap().published.message_count(), 0);

        // The historical promotion retry cannot withdraw a subsequently
        // certified cut, advance authority again or repeat its original refund.
        certify(&mut host, &roles.topology_observer, graph(1));
        let fresh = host.mediation_snapshot().unwrap();
        assert!(fresh.accepted.is_some());
        let canonical = bytes(&host);
        let inspection = host.inspect();
        assert_eq!(host.promote_policy_campaign(0, &permit).unwrap(), receipt);
        assert_eq!(host.mediation_snapshot().unwrap(), fresh);
        assert_eq!(host.inspect(), inspection);
        assert_eq!(bytes(&host), canonical);
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
    }
}
