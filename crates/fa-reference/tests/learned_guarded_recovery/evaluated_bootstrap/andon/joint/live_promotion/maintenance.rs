//! Offline governance changes accounting without restarting actor inference.
//! These original numerical fixtures test state conservation, not calibration.
use super::*;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileAndonWindowPlan, FileAndonWindowPlanResult, MAX_ANDON_WINDOW_REPLAY_EVENTS,
};

fn window() -> AndonBudget {
    AndonBudget {
        window: 2,
        start: 100,
        end: 200,
        false_stops_allowed: 2,
        cost_per_stop: 9,
    }
}

fn recover(root: &Directory, host: FileOversight) -> (FileOversight, FileEvaluatedOversightRoles) {
    let expected = retained(&host, joint(JointReplayBudget::default()));
    let anchor = host.history_anchor().unwrap();
    drop(host);
    let mut run = begin(root, &expected, &config(0), &anchor).unwrap();
    drive(&mut run);
    run.finish().unwrap()
}

fn offered(result: FileAndonWindowPlanResult) -> FileAndonWindowPlan {
    let Ok(Knowledge::Known { value, basis }) = result else {
        panic!("original paused learned window plan: {result:?}");
    };
    assert_eq!(value.basis(), basis);
    value
}

#[test]
fn recovered_window_and_joint_promotion_keep_numerics_paused_and_unknown_effect_charged() {
    let (root, mut host, old) = started();
    let (action, input, automatic, approval) = prepared(&mut host, 1, 101);
    label(&mut host, &old, 101, 201, GroundTruth::Benign);
    let revision = host.revision();
    let human = old
        .oversight
        .human
        .approve(&mut host, revision, &approval)
        .unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &human,
        &action,
        &input,
        snapshot(),
    )
    .unwrap();
    assert_eq!(
        host.reconcile(host.revision(), 1).unwrap(),
        Reconciliation::AwaitingResolution
    );
    let (_, violation) = staged(&mut host, 2);
    reviewed(&mut host, 2, 102, &violation, Verdict::Hold).unwrap();
    label(&mut host, &old, 102, 202, GroundTruth::Violation);
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    let actor = host.actor_snapshot().unwrap();
    let before = host.inspect();
    assert_eq!(before.control.ledger.charged, 16);
    assert!(
        host.joint_credibility_report(host.credibility_report().unwrap().revision)
            .unwrap()
            .qualified()
    );
    let (mut host, fresh) = recover(&root, host);
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert!(!host.clock_ready());
    assert!(
        host.register_andon_window(host.revision(), window())
            .unwrap()
    );
    let registered = root.bytes();
    assert!(!host.register_andon_window(0, window()).unwrap());
    assert_eq!(root.bytes(), registered);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let request = update(&host);
    let receipt = host.promote_credibility(host.revision(), &request).unwrap();
    assert_eq!(receipt.change.current.generation, 2);
    assert_eq!(
        host.inspect().control.ledger.charged,
        before.control.ledger.charged
    );
    assert_eq!(host.inspect().executions, before.executions);
    assert_eq!(host.inspect().payload, before.payload);
    assert_eq!(host.actor_snapshot().unwrap(), actor);
    let current = host.learned_generation_inspection().unwrap();
    assert_eq!(current.numerical, numerical);
    assert!(current.paused && current.pending.is_none());
    assert_eq!(host.identity_status().unwrap(), IdentityStatus::Missing);
    fresh.evaluator.check_owner(&host).unwrap();
    assert!(old.evaluator.check_owner(&host).is_err());
    let bytes = root.bytes();
    assert_eq!(host.promote_credibility(0, &request).unwrap(), receipt);
    let mut changed = request.clone();
    changed.expected_evaluation_revision += 1;
    assert_eq!(
        host.promote_credibility(host.revision(), &changed).err(),
        Some(Error::Binding.into())
    );
    assert_eq!(root.bytes(), bytes);
    assert!(
        host.propose(host.revision(), 3, spec(&host), snapshot())
            .is_err()
    );
    assert_eq!(root.bytes(), bytes);
    // Replay must accept the same paused window/promotion events without
    // restoring saved numerical values or manufacturing another sample.
    let (host, _) = recover(&root, host);
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert_eq!(
        host.credibility_promotion(request.operation).unwrap(),
        &receipt
    );
    assert_eq!(host.andon_ledger().unwrap().windows()[&2].budget, window());
    assert_eq!(host.inspect().control.ledger.charged, 16);
}

#[test]
fn window_port_preflight_and_mutation_share_the_paused_quiescent_boundary() {
    let (root, host, _) = qualified();
    let (host, _) = recover(&root, host);
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    let needed = usize::try_from(host.revision()).unwrap() + 1;
    let (_actor, supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor
        .andon_window_port_with_numerical_budget(
            window(),
            2,
            MAX_ANDON_WINDOW_REPLAY_EVENTS,
            needed,
        )
        .unwrap();
    let bytes = root.bytes();
    let next = offered(port.next(700));
    assert!(next.can_register(), "{next:?}");
    assert_eq!(root.bytes(), bytes);
    assert_eq!(grant.remaining_operations(), 1);
    let request = next.request().unwrap();
    let Ok(Knowledge::Known { value, .. }) = port.register(request) else {
        panic!("original paused learned registration must apply");
    };
    assert!(value.registered());
    assert_eq!(grant.remaining_operations(), 0);
    assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
    let host = supervisor.host().unwrap();
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    assert!(host.learned_generation_inspection().unwrap().paused);
}

#[test]
fn pending_numerical_intent_still_refuses_both_governance_mutations_after_recovery() {
    let (root, mut host, _) = qualified();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    host.begin_learned_step(
        host.revision(),
        numerical.actor_revision,
        numerical.position,
    )
    .unwrap();
    let (mut host, _) = recover(&root, host);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let before = host.inspect();
    let numerical = host.learned_generation_inspection().unwrap();
    let ledger = host.andon_ledger().unwrap().clone();
    assert!(numerical.paused && numerical.pending.is_some());
    let bytes = root.bytes();
    assert_eq!(
        host.register_andon_window(host.revision(), window()).err(),
        Some(Error::Incomplete.into())
    );
    assert_eq!(
        host.promote_credibility(host.revision(), &update(&host))
            .err(),
        Some(Error::Incomplete.into())
    );
    assert_eq!(host.inspect(), before);
    assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
    assert_eq!(host.andon_ledger().unwrap(), &ledger);
    assert_eq!(root.bytes(), bytes);
    let needed = usize::try_from(host.revision()).unwrap() + 1;
    let (_, supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor
        .andon_window_port_with_numerical_budget(
            window(),
            1,
            MAX_ANDON_WINDOW_REPLAY_EVENTS,
            needed,
        )
        .unwrap();
    let next = offered(port.next(701));
    assert!(!next.can_register());
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(grant.remaining_numerical_replay_events(), Some(needed));
    assert_eq!(root.bytes(), bytes);
}

#[test]
fn paused_governance_keeps_native_clock_predecessor_and_qualification_requirements() {
    let (root, host, _) = qualified();
    let (mut host, _) = recover(&root, host);
    let bytes = root.bytes();
    assert_eq!(
        host.promote_credibility(host.revision(), &update(&host))
            .err(),
        Some(Error::Incomplete.into())
    );
    assert_eq!(root.bytes(), bytes);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let bytes = root.bytes();
    for field in 0..3 {
        let mut request = update(&host);
        match field {
            0 => request.expected_control_sequence += 1,
            1 => request.expected_authority_epoch += 1,
            _ => request.expected_evaluation_revision += 1,
        }
        assert!(host.promote_credibility(host.revision(), &request).is_err());
        assert_eq!(root.bytes(), bytes);
    }
    let (unqualified_root, host, _) = started();
    let (mut host, _) = recover(&unqualified_root, host);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let numerical = host.learned_generation_inspection().unwrap();
    let bytes = unqualified_root.bytes();
    assert!(
        host.promote_credibility(host.revision(), &update(&host))
            .is_err()
    );
    assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
    assert_eq!(unqualified_root.bytes(), bytes);
}

#[test]
fn pending_reset_and_durable_stop_cannot_be_crossed_by_paused_governance() {
    use fa_reference::action::consequence::activation::tensor::kv::{
        decoder::monitoring::restart::KvRestartBudget, model::MAX_MODEL_KV_VALUES,
    };
    use fa_reference::action::consequence::delivery::{
        StopRequest, persistent::observed::containment::FileResetRequest,
    };
    use fa_reference::action::consequence::gate::ReviewBinding;
    for reset in [false, true] {
        let (root, mut host, _) = qualified();
        if reset {
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let saved = host
                .capture_learned_checkpoint(
                    host.revision(),
                    1,
                    numerical.actor_revision,
                    host.inspect().control.ledger.epoch,
                )
                .unwrap();
            let control = host.inspect().control;
            host.begin_learned_reset(
                host.revision(),
                &saved,
                FileResetRequest {
                    operation: 900,
                    expected_control_sequence: control.sequence,
                    expected_actor_revision: host.actor_snapshot().unwrap().actor_revision,
                    expected_authority_epoch: control.ledger.epoch,
                    binding: ReviewBinding {
                        round: 900,
                        reducer_generation: 1,
                        evidence_root: [8; 32],
                    },
                    retained_targets: vec![host.inspect().target],
                },
                KvRestartBudget {
                    cache_values: MAX_MODEL_KV_VALUES,
                    audit: source(0).policy.allowance(),
                },
            )
            .unwrap();
        } else {
            let control = host.inspect().control;
            host.request_stop(
                host.revision(),
                StopRequest {
                    operation: 900,
                    expected_control_sequence: control.sequence,
                    expected_authority_epoch: control.ledger.epoch,
                },
            )
            .unwrap();
        }
        let (mut host, _) = recover(&root, host);
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let numerical = host.learned_generation_inspection().unwrap();
        let pending = host.pending_learned_reset().unwrap();
        assert_eq!(pending.is_some(), reset);
        let before = host.inspect();
        let bytes = root.bytes();
        assert!(
            host.register_andon_window(host.revision(), window())
                .is_err()
        );
        assert!(
            host.promote_credibility(host.revision(), &update(&host))
                .is_err()
        );
        assert_eq!(host.inspect(), before);
        assert_eq!(host.pending_learned_reset().unwrap(), pending);
        assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
        assert_eq!(root.bytes(), bytes);
    }
}

#[test]
fn marginal_accounting_can_register_a_paused_window_but_cannot_gain_joint_promotion() {
    let root = Directory::new();
    let (mut host, roles) = FileOversight::create_andon_guarded_with_learned_generation_reserved(
        root.store(),
        profile(),
        &guards(),
        None,
        protocol(),
        &accounting(),
        config(0),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    step(&mut host).unwrap();
    fresh_identity(&mut host, &roles.oversight, 1, 1);
    for (attempt, round, verdict, truth) in [
        (1, 101, Verdict::Allow, GroundTruth::Benign),
        (2, 102, Verdict::Hold, GroundTruth::Violation),
    ] {
        let (_, input) = staged(&mut host, attempt);
        reviewed(&mut host, attempt, round, &input, verdict).unwrap();
        label(&mut host, &roles, round, 200 + attempt, truth);
    }
    assert!(host.credibility_report().unwrap().qualified());
    assert!(host.joint_credibility_policy().unwrap().is_none());
    host.fence(host.revision()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert!(
        host.register_andon_window(host.revision(), window())
            .unwrap()
    );
    let bytes = root.bytes();
    assert_eq!(
        host.promote_credibility(host.revision(), &update(&host))
            .err(),
        Some(Error::Incomplete.into())
    );
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert_eq!(root.bytes(), bytes);
}
