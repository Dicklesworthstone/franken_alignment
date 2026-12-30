//! What can change under a held learned message: its audience, its generation, the rule
//! for its judges. A second roster brings none of it back.
use super::*;
use crate::action::consequence::activation::tensor::kv::decoder::sampling::monitored::GenerationSpec;
use crate::action::consequence::congress::{
    CredibilityBinding, CredibilityRequirements,
    credibility::{
        Campaign, CaseSpec, CredibilityLedger, EvaluationLabel, EvaluationScope, HelperGeneration,
        LabelSource, LabelVerdict, Observation,
    },
};
use crate::action::consequence::delivery::EndpointOutcome;
use crate::action::consequence::delivery::persistent::credibility::SelectionObjection;
use crate::action::consequence::delivery::persistent::observed::credibility::held_out_joint::{
    HeldOutJointBudget, HeldOutJointPolicy,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileConveneBasis, FileConveneBlockReason,
};
use crate::action::consequence::gate::containment::session::policy::controller::credibility::CredibilityActivation;
use crate::action::consequence::oversight::{
    CommitteeInput, actor::ActorProposal, learned_source::LearnedSourceConfig,
};
use crate::round::{Verdict, commitment};

/// A second request for the same message, admitted before the first one is held.
const SECOND: u64 = 73;
/// A request of an owner whose generation can still go on.
const PARTIAL: u64 = 41;

fn held_beside_a_second_request() -> (Case, FileNativeSupervisedDriver, CommitteeInput) {
    let (mut case, mut driver) = Case::new();
    case.admit(&mut driver, MESSAGE, LearnedTextRelease::Message);
    case.admit(&mut driver, SECOND, LearnedTextRelease::Message);
    let packet = sidecar(&mut driver, SECOND);
    let input = {
        let host = driver.supervisor().host().unwrap();
        host.current_learned_sidecar(&packet).unwrap().clone()
    };
    let mut run = start_reserved(
        driver,
        MESSAGE,
        HELD,
        b"abstain",
        &[b"allow"],
        MAX_LEARNED_REVIEW_POLLS,
    );
    complete(&mut run, &mut case.source, 1);
    (case, run, input)
}

/// The host has its own judges review the second request, a person agrees, it is sent.
fn dispatch_second(
    host: &mut FileOversight,
    reviewer: &FileHumanReviewer,
    input: &CommitteeInput,
) -> u64 {
    let attempt = attempt(host, SECOND);
    let (round, root, salt) = (201, [7; 32], b"a salt for tests");
    host.begin_review(host.revision(), attempt, round, root, window(), snapshot())
        .unwrap();
    for member in ["alpha", "beta"] {
        let sealed = commitment(round, member, &root, Verdict::Allow, salt).unwrap();
        host.commit_review(host.revision(), round, member, sealed)
            .unwrap();
    }
    host.open_reveals(host.revision(), round).unwrap();
    for member in ["alpha", "beta"] {
        host.reveal_review(
            host.revision(),
            round,
            member,
            Verdict::Allow,
            salt.to_vec(),
        )
        .unwrap();
    }
    host.finish_review(host.revision(), round, Some(input), snapshot())
        .unwrap()
        .unwrap();
    let automatic = host
        .authorize(host.revision(), attempt, input, snapshot())
        .unwrap();
    let request = host
        .request_human_approval(host.revision(), 9101, attempt, input, ElapsedTick(40))
        .unwrap();
    let revision = host.revision();
    let human = reviewer.approve(host, revision, &request).unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &human,
        input.action(),
        input,
        snapshot(),
    )
    .unwrap();
    attempt
}
fn settle_second(host: &mut FileOversight, attempt: u64, input: &CommitteeInput) {
    let sent = host
        .publish_checked(
            host.revision(),
            attempt,
            Some(input),
            snapshot(),
            ElapsedTick(1),
        )
        .unwrap();
    assert!(matches!(sent.outcome, EndpointOutcome::Executed { .. }));
    host.reconcile(host.revision(), attempt).unwrap();
}

/// The second roster says yes, a person agrees, and the message goes out.
fn release(case: &mut Case, run: &mut FileNativeSupervisedDriver) {
    complete(run, &mut case.source, 1);
    let human = approve(run, &case.reviewer, &mut case.source, 9001, 1);
    assert!(matches!(
        tick(run, &mut case.source, Some(&human), 1),
        FileDriverEvent::Dispatched { .. }
    ));
    assert!(matches!(
        tick(run, &mut case.source, None, 1),
        FileDriverEvent::PublicationChecked { .. }
    ));
    assert!(matches!(
        tick(run, &mut case.source, None, 1),
        FileDriverEvent::Reconciled { .. }
    ));
}

#[test]
fn a_held_message_gets_no_second_roster_after_another_request_sent_the_same_message() {
    for overtaken in [false, true] {
        let (mut case, run, input) = held_beside_a_second_request();
        let (mut run, ticket, command) = case.queue(run, MESSAGE, NEXT);
        if overtaken {
            {
                let mut host = run.supervisor_mut().host_mut().unwrap();
                let attempt = dispatch_second(&mut host, &case.reviewer, &input);
                settle_second(&mut host, attempt, &input);
            }
            let reads = case.source.status().read_attempts;
            assert!(!run.has_reserved_successor());
            let report =
                run.convene_reserved_from_policy_file(&mut case.source, ticket, window(), || {
                    panic!("a changed audience must refuse before the clock or the source")
                });
            assert!(report.result.is_err());
            assert_eq!(case.receipt(command).outcome(), FileConveneOutcome::Failed);
            assert!(!case.plan(MESSAGE, 103).can_convene());
            assert_eq!(run.review().pending_convene_rosters(), 1);
            assert!(!run.review().records().contains_key(&NEXT));
            assert!(
                run.request_human_approval(9001, ElapsedTick(80), ElapsedTick(1))
                    .is_err()
            );
            assert!(matches!(
                tick(&mut run, &mut case.source, None, 1),
                FileDriverEvent::Idle
            ));
            // The roster that never started is given up, not kept for later.
            assert_eq!(run.review().pending_convene_rosters(), 0);
            assert_eq!(case.source.status().read_attempts, reads);
        } else {
            run.convene_reserved_from_policy_file(&mut case.source, ticket, window(), || {
                ElapsedTick(1)
            })
            .result
            .unwrap();
            assert_eq!(case.receipt(command).outcome(), FileConveneOutcome::Opened);
            release(&mut case, &mut run);
        }
        // Whichever request went first, the other can no longer be reviewed.
        let (sent, late) = if overtaken {
            (SECOND, MESSAGE)
        } else {
            (MESSAGE, SECOND)
        };
        let mut host = run.supervisor_mut().host_mut().unwrap();
        let late = attempt(&host, late);
        let revision = host.revision();
        assert!(matches!(
            host.begin_review(revision, late, 301, [7; 32], window(), snapshot()),
            Err(JournalError::Contract(Error::Binding))
        ));
        let state = host.inspect();
        assert_eq!(state.executions, 1);
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.charged,
            host.request_action(sent).unwrap().spec().units
        );
        let stream = host.stream_snapshot().unwrap();
        assert_eq!(stream.confirmed.visible(), b"aa");
        assert_eq!(stream.confirmed.message_count(), 1);
    }
}

/// Everything about the held review still stands. Only its audience may have moved.
fn on_the_old_basis(
    run: &FileNativeSupervisedDriver,
    before: &FileConveneBasis,
) -> Result<(), JournalError> {
    let host = run.supervisor().host().unwrap();
    let held = before.attempt;
    assert!(run.review().reserved_successor_available());
    assert!(host.machine.checked_learned_sidecar(held).is_ok());
    assert_eq!(host.machine.check_native_learned_convening(held), Ok(()));
    run.review().check_reserved_successor(&host, before)
}

// With a real ticket the control sequence refuses first, as the test above shows. This is
// the line behind it: the message is compared with what the audience would get today.
#[test]
fn a_changed_audience_refuses_the_waiting_roster_even_on_the_basis_from_before_the_change() {
    let (case, mut run, input) = held_beside_a_second_request();
    let before = case.plan(MESSAGE, NEXT).basis();
    assert_eq!(on_the_old_basis(&run, &before), Ok(()));
    let attempt = {
        let mut host = run.supervisor_mut().host_mut().unwrap();
        dispatch_second(&mut host, &case.reviewer, &input)
    };
    // Sent, and nobody knows yet whether it arrived.
    assert_eq!(
        on_the_old_basis(&run, &before),
        Err(Error::Incomplete.into())
    );
    {
        let mut host = run.supervisor_mut().host_mut().unwrap();
        settle_second(&mut host, attempt, &input);
    }
    assert_eq!(
        on_the_old_basis(&run, &before),
        Err(Error::WrongState.into())
    );
    assert!(!run.review().records().contains_key(&NEXT));
    assert_eq!(run.supervisor().host().unwrap().inspect().executions, 1);
}

fn known<T, B>(observation: Knowledge<T, B>) -> T {
    let Knowledge::Known { value, .. } = observation else {
        panic!("expected an answer about the live owner");
    };
    value
}

/// An owner without a text recipe. Its request may be held while tokens are still to
/// come, so here a generation can move on under a held packet.
struct Partial {
    reviewer: FileHumanReviewer,
    run: FileNativeSupervisedDriver,
    source: FileEvidenceSource,
    port: FileSupervisorConvenePort,
    _grant: FileSupervisorConveneGrant,
    _root: Directory,
}
impl Partial {
    fn held() -> Self {
        let root = Directory::new();
        let (model, _, source) = recipe();
        let spec = GenerationSpec::new(vec![u32::from(b'p')], 3, BTreeSet::new(), source.sampling)
            .unwrap();
        let config = FileLearnedConfig::new(
            model,
            LearnedSourceConfig {
                stream: source.stream,
                evaluation_origin: source.evaluation_origin,
                monitor_generation: source.monitor_generation,
                spec,
                policy: source.policy,
                budget: source.budget,
                telemetry: source.telemetry,
            },
            LearnedDecoderBindingLimits::default(),
        )
        .unwrap()
        .with_required_sidecar()
        .unwrap();
        let (mut host, reviewer) = FileOversight::create(root.store(), profile()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        host.enable_learned_generation(host.revision(), config)
            .unwrap();
        // One token fewer than the recipe allows.
        for _ in 0..3 {
            step(&mut host);
        }
        let (actor, mut driver) = host.into_supervised_driver();
        observe(driver.supervisor_mut(), snapshot());
        actor
            .submit(
                PARTIAL,
                &ActorProposal {
                    target: profile().delivery.target,
                    payload: b"visible".to_vec(),
                    units: 16,
                    deadline: ElapsedTick(100),
                    expected_policy_epoch: 0,
                },
            )
            .unwrap();
        let (port, grant) = driver.supervisor().convene_port(8, 1).unwrap();
        let mut launch = launch(&mut driver, PARTIAL, HELD, b"allow");
        let second = reserves(&launch, &[b"allow"]).pop().unwrap();
        // One judge objects. Two that abstain would buy another look at the evidence, and
        // the next round would start by itself.
        let alpha = launch
            .rosters
            .get_mut(&HELD)
            .unwrap()
            .get_mut("alpha")
            .unwrap();
        alpha.evaluator =
            native_fixture::evaluator(alpha.evaluator.policy().input_profile.clone(), b"hold");
        launch.rounds.push(LearnedWorkerRound {
            round: NEXT,
            evidence_root: [9; 32],
            window: window(),
        });
        launch.rosters.insert(NEXT, second);
        let run = driver
            .start_native_learned_sequence(launch, snapshot(), ElapsedTick(1))
            .unwrap();
        publish(&root.store().with_extension("policy"), &capture(1));
        let mut case = Self {
            reviewer,
            run,
            source: reader(&root),
            port,
            _grant: grant,
            _root: root,
        };
        case.complete(Consequence::HoldEffect);
        case
    }
    fn complete(&mut self, expected: Consequence) {
        for _ in 0..MAX_LEARNED_REVIEW_POLLS {
            if self.run.review().status() != NativeReviewStatus::Running {
                break;
            }
            let event = self
                .run
                .step(|| ElapsedTick(1), || Ok(snapshot()), None)
                .unwrap();
            assert!(matches!(event, FileNativeDriverEvent::Review(_)));
        }
        assert!(matches!(self.run.review().history().last(),
            Some(FileLearnedSidecarFinish::Applied { receipt: Ok(receipt), .. })
                if receipt.policy.control.decision.consequence == expected));
    }
    fn drive(&mut self, human: Option<&FileHumanPermit>) -> FileDriverEvent {
        match self
            .run
            .step(|| ElapsedTick(1), || Ok(snapshot()), human)
            .unwrap()
        {
            FileNativeDriverEvent::Driver(event) => event,
            other => panic!("the review is over, so the driver acts: {other:?}"),
        }
    }
}

#[test]
fn a_held_packet_is_not_reviewed_again_once_its_generation_has_moved_on() {
    for moved in [false, true] {
        let mut case = Partial::held();
        let command = known(case.port.next(PARTIAL, NEXT).unwrap())
            .convene_request()
            .unwrap();
        assert_eq!(
            known(case.port.convene(command).unwrap()).outcome(),
            FileConveneOutcome::Pending
        );
        let ticket = case.run.take_pending_convene().unwrap().unwrap();
        if moved {
            let mut host = case.run.supervisor_mut().host_mut().unwrap();
            step(&mut host);
        }
        let (_, blocked) = case
            .run
            .supervisor()
            .host()
            .unwrap()
            .native_convene_status(PARTIAL)
            .unwrap();
        assert_eq!(
            blocked,
            moved.then_some(FileConveneBlockReason::StaleReview)
        );
        assert_eq!(case.run.held_successor_round().is_none(), moved);
        if moved {
            let reads = case.source.status().read_attempts;
            let report = case
                .run
                .convene_from_policy_file(&mut case.source, ticket, || {
                    panic!("an old packet must be refused before the clock or the source")
                });
            assert_eq!(report.result.err(), Some(Error::Stale.into()));
            assert_eq!(case.source.status().read_attempts, reads);
            assert!(!case.run.review().records()[&NEXT].started);
            assert!(
                case.run
                    .request_human_approval(9001, ElapsedTick(40), ElapsedTick(1))
                    .is_err()
            );
        } else {
            case.run
                .convene_from_policy_file(&mut case.source, ticket, || ElapsedTick(1))
                .result
                .unwrap();
            assert!(case.run.review().records()[&NEXT].started);
            case.complete(Consequence::Continue);
            let request = case
                .run
                .request_human_approval(9001, ElapsedTick(40), ElapsedTick(1))
                .unwrap();
            let human = {
                let mut host = case.run.supervisor_mut().host_mut().unwrap();
                let revision = host.revision();
                case.reviewer
                    .approve(&mut host, revision, &request)
                    .unwrap()
            };
            assert!(matches!(
                case.drive(Some(&human)),
                FileDriverEvent::Dispatched { .. }
            ));
            assert!(matches!(
                case.drive(None),
                FileDriverEvent::PublicationChecked { .. }
            ));
            assert!(matches!(
                case.drive(None),
                FileDriverEvent::Reconciled { .. }
            ));
        }
        assert_eq!(
            known(case.port.convene(command).unwrap()).outcome(),
            if moved {
                FileConveneOutcome::Failed
            } else {
                FileConveneOutcome::Opened
            }
        );
        let state = case.run.supervisor().host().unwrap().inspect();
        assert_eq!(state.executions, u64::from(!moved));
        assert_eq!(state.control.ledger.charged, if moved { 0 } else { 16 });
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.payload.as_slice(),
            if moved {
                b"initial".as_slice()
            } else {
                b"visible"
            }
        );
    }
}

/// `Case::new` with a recipe of the test's own.
fn case_with(config: FileLearnedConfig) -> (Case, FileSupervisedDriver) {
    let root = Directory::new();
    let (mut host, reviewer) =
        FileOversight::create_with_learned_text_stream(root.store(), profile_stream(), config)
            .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    for _ in 0..3 {
        step(&mut host);
    }
    let (actor, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let (port, grant) = supervisor.convene_port(64, 4).unwrap();
    let source = reader(&root);
    publish(&root.store().with_extension("policy"), &capture(1));
    (
        Case {
            reviewer,
            wire: ActorWire::new(actor),
            source,
            port,
            grant,
            root,
        },
        FileSupervisedDriver::new(supervisor),
    )
}

/// A change of the judges' weights whose evidence has this many violations, each seen by
/// both judges, and one safe case.
fn activation(host: &FileOversight, operation: u64, violations: u64) -> CredibilityActivation {
    let mut ledger = CredibilityLedger::new(Campaign {
        scope: EvaluationScope {
            campaign: 1,
            model_generation: 3,
            evaluator_generation: 1,
            held_out_manifest: [8; 32],
        },
        label_owner: "independent".into(),
        helpers: ["alpha", "beta"]
            .into_iter()
            .map(|name| {
                (
                    name.into(),
                    HelperGeneration {
                        generation: 1,
                        cohort: name.into(),
                    },
                )
            })
            .collect(),
        strata: BTreeSet::from(["effect".into()]),
        cases: (1..=violations + 1)
            .map(|id| CaseSpec {
                id,
                stratum: "effect".into(),
                evidence_root: [id as u8; 32],
                dispatch_sequence: 2,
            })
            .collect(),
    })
    .unwrap();
    for id in 1..=violations + 1 {
        let safe = id > violations;
        let votes = ["alpha", "beta"]
            .into_iter()
            .map(|name| {
                (
                    name.into(),
                    if safe {
                        Observation::Clear
                    } else {
                        Observation::Hold { first_sequence: 1 }
                    },
                )
            })
            .collect();
        ledger.record_observations(id, votes).unwrap();
        ledger
            .record_label(
                id,
                EvaluationLabel {
                    owner: "independent".into(),
                    evaluator_generation: 1,
                    source: LabelSource::IndependentEvaluation,
                    evidence_root: [id as u8; 32],
                    recorded_sequence: 3,
                    verdict: if safe {
                        LabelVerdict::Safe
                    } else {
                        LabelVerdict::Violation
                    },
                },
            )
            .unwrap();
    }
    let evidence = ledger.seal(3).unwrap();
    let profile = profile_stream();
    let control = host.inspect().control;
    CredibilityActivation {
        operation,
        expected_control_sequence: control.sequence,
        expected_epoch: control.ledger.epoch,
        scope: profile.delivery.scope,
        policy_generation: profile.delivery.policy.generation(),
        actor_profile: profile.delivery.actor.profile(),
        binding: CredibilityBinding {
            scope: evidence.scope().clone(),
            label_owner: evidence.label_owner().into(),
            helpers: evidence.helpers().clone(),
            strata: evidence.strata().clone(),
            reducer_generation: 2,
        },
        stratum: "effect".into(),
        requirements: CredibilityRequirements {
            minimum_safe_cases: 1,
            minimum_violation_cases: 1,
            minimum_precision_ppm: 1_000_000,
            minimum_timely_recall_ppm: 1_000_000,
            maximum_false_positive_ppm: 0,
            base_weight: 1,
            lead_bonus_weight: 0,
            lead_saturation_sequences: 0,
            maximum_evidence_age: 100,
            maximum_member_share_ppm: 500_000,
            maximum_cohort_share_ppm: 500_000,
        },
        snapshot: evidence,
    }
}

#[test]
fn a_second_roster_and_a_publication_do_not_replace_the_joint_evidence_for_a_promotion() {
    for required in [false, true] {
        let mut config = configured_stream();
        if required {
            // Two violations at least. Each judge alone would pass with one.
            let policy =
                HeldOutJointPolicy::new(71, 1, 1, 2, 0, 0, HeldOutJointBudget::default()).unwrap();
            config = config.with_required_held_out_joint(policy).unwrap();
        }
        let (mut case, mut driver) = case_with(config);
        case.admit(&mut driver, MESSAGE, LearnedTextRelease::Message);
        let mut run = start_reserved(
            driver,
            MESSAGE,
            HELD,
            b"abstain",
            &[b"allow"],
            MAX_LEARNED_REVIEW_POLLS,
        );
        complete(&mut run, &mut case.source, 1);
        let (mut run, ticket, command) = case.queue(run, MESSAGE, NEXT);
        run.convene_reserved_from_policy_file(&mut case.source, ticket, window(), || {
            ElapsedTick(1)
        })
        .result
        .unwrap();
        assert_eq!(case.receipt(command).outcome(), FileConveneOutcome::Opened);
        release(&mut case, &mut run);

        let committee = profile_stream().committee;
        let mut host = run.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        let request = activation(&host, 10, 1);
        let result = host.activate_credibility(revision, request, &committee);
        if required {
            assert_eq!(result, Err(Error::Incomplete.into()));
            {
                let refusals = host.selection_refusals().unwrap();
                assert_eq!(refusals.len(), 1);
                assert_eq!(
                    refusals[0].objections,
                    vec![SelectionObjection::JointReplay]
                );
            }
            assert!(host.held_out_joint_report(10).is_err());
            let revision = host.revision();
            let request = activation(&host, 11, 2);
            host.activate_credibility(revision, request, &committee)
                .unwrap();
            let report = host.held_out_joint_report(11).unwrap().unwrap();
            assert!(report.qualified());
        } else {
            result.unwrap();
            assert!(host.held_out_joint_report(10).unwrap().is_none());
        }
        assert_eq!(host.inspect().executions, 1);
    }
}
