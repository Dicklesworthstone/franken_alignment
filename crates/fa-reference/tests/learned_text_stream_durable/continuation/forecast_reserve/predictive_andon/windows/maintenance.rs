//! Original paused predictors retain numerical work, independent accounting and
//! exact replay custody across offline maintenance. Synthetic ballots exercise
//! qualification and effect-key separation, not empirical detector accuracy.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::credibility::FileCredibilityUpdate;

fn recover(
    root: &Directory,
    host: FileOversight,
    selected_profile: &FileOversightProfile,
    config: &FileLearnedConfig,
    selected_joint: Option<JointPromotionPolicy>,
) -> (FileOversight, FilePredictiveRoles) {
    let expected = retained(&host, selected_profile, config, selected_joint);
    let anchor = host.history_anchor().unwrap();
    drop(host);
    let mut run = begin(root, selected_profile, config, &expected, &anchor)
        .unwrap()
        .require_recovery_reserve(RecoveryReserve::terminal())
        .unwrap();
    drive(&mut run).unwrap();
    run.finish().unwrap()
}

fn update(host: &FileOversight) -> FileCredibilityUpdate {
    let before = host.inspect();
    FileCredibilityUpdate {
        operation: 802,
        expected_control_sequence: before.control.sequence,
        expected_authority_epoch: before.control.ledger.epoch,
        expected_evaluation_revision: host.credibility_report().unwrap().revision,
    }
}

#[test]
fn recovered_settled_raw_and_owned_windows_preserve_exhausted_prediction_and_false_stop_history() {
    for owned in [false, true] {
        for selected_joint in [None, Some(joint(71))] {
            let root = Directory::new();
            // The original one-job predictor is exhausted by this real sample.
            // Registering an accounting window cannot require or renew a job.
            let config = one_prediction(owned);
            let selected_profile = profile();
            let (mut host, roles) =
                create(&root, selected_profile.clone(), &config, selected_joint);
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            step(&mut host);
            Pending::new(&mut host, &roles, owned).finish(&mut host);
            let (attempt, _) = request(&mut host, 71, Some("A"));
            held_case(&mut host, attempt, 101);
            assess(&mut host, &roles, 101, 7, GroundTruth::Benign).unwrap();
            let before = host.inspect();
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let actor = host.actor_snapshot().unwrap();
            let mut evidence = host.action_consistency_snapshot().unwrap();
            let mut learned = owned.then(|| host.learned_action_consistency_snapshot().unwrap());
            let report = host.credibility_report().unwrap();
            let previous_window = host.andon_ledger().unwrap().windows()[&1].clone();
            assert_eq!(evidence.evidence.samples(), 1);
            assert!(!evidence.coverage_lost && !evidence.evidence.crossed());
            assert_eq!(previous_window.total_cost, 7);
            let (mut host, fresh) =
                recover(&root, host, &selected_profile, &config, selected_joint);
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert!(!host.clock_ready());
            assert!(
                host.register_andon_window(host.revision(), window())
                    .unwrap()
            );
            assert_eq!(host.revision(), before.revision + 2);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.actor_snapshot().unwrap(), actor);
            assert_eq!(host.credibility_report().unwrap(), report);
            assert_eq!(host.andon_ledger().unwrap().windows()[&1], previous_window);
            assert_eq!(
                host.inspect().control.ledger.charged,
                before.control.ledger.charged
            );
            assert_eq!(host.inspect().executions, before.executions);
            assert_eq!(host.inspect().payload, before.payload);
            evidence.journal_revision = host.revision();
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            if let Some(expected) = learned.as_mut() {
                expected.consistency.journal_revision = host.revision();
                assert_eq!(
                    host.learned_action_consistency_snapshot().unwrap(),
                    *expected
                );
            }
            fresh
                .evaluator
                .as_ref()
                .unwrap()
                .check_owner(&host)
                .unwrap();
            assert!(
                roles
                    .evaluator
                    .as_ref()
                    .unwrap()
                    .check_owner(&host)
                    .is_err()
            );
            let bytes = root.files();
            assert!(!host.register_andon_window(0, window()).unwrap());
            assert_eq!(root.files(), bytes);

            // Canonical replay must accept the same paused accounting event.
            // It keeps the original finite recipe and never synthesizes a draw.
            let (host, _) = recover(&root, host, &selected_profile, &config, selected_joint);
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.andon_ledger().unwrap().windows()[&2].budget, window());
            assert_eq!(host.andon_ledger().unwrap().windows()[&1], previous_window);
            evidence.journal_revision = host.revision();
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            if let Some(expected) = learned.as_mut() {
                expected.consistency.journal_revision = host.revision();
                assert_eq!(
                    host.learned_action_consistency_snapshot().unwrap(),
                    *expected
                );
            }
        }
    }
}

#[test]
fn recovered_predictive_joint_promotion_preserves_original_samples_charges_and_paused_numerics() {
    for (owned, exhausted) in [(false, false), (true, false), (false, true), (true, true)] {
        let root = Directory::new();
        let config = if exhausted {
            finite_predictions(owned, 2)
        } else {
            configured(owned)
        };
        let mut selected_profile = profile();
        // A perfectly labelled original member can change from weight one to
        // two under the original cap; promotion must perform an actual change.
        selected_profile.delivery.congress.caps.per_member = 2;
        selected_profile.delivery.congress.caps.per_cohort = 2;
        let (mut host, roles) = create(&root, selected_profile.clone(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        Pending::new(&mut host, &roles, owned).finish(&mut host);
        confirm(&mut host, &roles, 71, Some("A"), 2);
        let ticket = host.evaluation_ticket(101).unwrap();
        let revision = host.revision();
        roles
            .evaluator
            .as_ref()
            .unwrap()
            .assess(
                &mut host,
                revision,
                &ticket,
                Assessment {
                    origin: 201,
                    evidence_id: [7; 32],
                    truth: GroundTruth::Benign,
                },
            )
            .unwrap();
        finish_forecast(&mut host, &roles, owned);
        let (attempt, _) = request(&mut host, 72, None);
        held_case(&mut host, attempt, 102);
        let ticket = host.evaluation_ticket(102).unwrap();
        let revision = host.revision();
        roles
            .evaluator
            .as_ref()
            .unwrap()
            .assess(
                &mut host,
                revision,
                &ticket,
                Assessment {
                    origin: 202,
                    evidence_id: [8; 32],
                    truth: GroundTruth::Violation,
                },
            )
            .unwrap();
        let report = host.credibility_report().unwrap();
        assert!(report.qualified());
        let joint_report = host.joint_credibility_report(report.revision).unwrap();
        assert!(joint_report.qualified());
        assert_eq!(joint_report.baseline.members["reviewer"].weight, 1);
        assert_eq!(joint_report.candidate.members["reviewer"].weight, 2);
        let before = host.inspect();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let actor = host.actor_snapshot().unwrap();
        let mut evidence = host.action_consistency_snapshot().unwrap();
        let mut learned = owned.then(|| host.learned_action_consistency_snapshot().unwrap());
        let ledger = host.andon_ledger().unwrap().clone();
        assert_eq!(evidence.evidence.samples(), 2);
        assert!(before.control.ledger.charged > 0);
        assert_eq!(before.executions, 1);
        let (mut host, _) = recover(&root, host, &selected_profile, &config, Some(joint(71)));

        // A fresh clock and every exact predecessor remain necessary.
        let bytes = root.files();
        assert_eq!(
            host.promote_credibility(host.revision(), &update(&host))
                .err(),
            Some(Error::Incomplete.into())
        );
        assert_eq!(root.files(), bytes);
        host.observe_time(host.revision(), ElapsedTick(3)).unwrap();
        let request = update(&host);
        for field in 0..3 {
            let mut stale = request.clone();
            match field {
                0 => stale.expected_control_sequence += 1,
                1 => stale.expected_authority_epoch += 1,
                _ => stale.expected_evaluation_revision += 1,
            }
            let bytes = root.files();
            assert!(host.promote_credibility(host.revision(), &stale).is_err());
            assert_eq!(root.files(), bytes);
        }
        if exhausted {
            // Native marginal and joint labels are both qualified, but the
            // original future prediction allowance is empty. Maintenance may
            // retain accounting; it cannot make the policy executable again.
            let bytes = root.files();
            let unchanged = host.inspect();
            let current = host.learned_generation_inspection().unwrap();
            let prediction = host.action_consistency_snapshot().unwrap();
            assert_eq!(
                host.promote_credibility(host.revision(), &request).err(),
                Some(Error::Incomplete.into())
            );
            assert_eq!(root.files(), bytes);
            assert_eq!(host.inspect(), unchanged);
            assert_eq!(host.learned_generation_inspection().unwrap(), current);
            assert_eq!(host.action_consistency_snapshot().unwrap(), prediction);
            assert!(
                host.register_andon_window(host.revision(), window())
                    .unwrap()
            );
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert!(host.learned_generation_inspection().unwrap().paused);
            continue;
        }
        let receipt = host.promote_credibility(host.revision(), &request).unwrap();
        assert_eq!(receipt.change.current.generation, 2);
        assert_eq!(receipt.change.current.members["reviewer"].weight, 2);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert!(host.learned_generation_inspection().unwrap().paused);
        assert_eq!(host.actor_snapshot().unwrap(), actor);
        assert_eq!(host.inspect().executions, before.executions);
        assert_eq!(host.inspect().payload, before.payload);
        assert_eq!(
            host.inspect().control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(host.andon_ledger().unwrap(), &ledger);
        evidence.journal_revision = host.revision();
        assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
        if let Some(expected) = learned.as_mut() {
            expected.consistency.journal_revision = host.revision();
            assert_eq!(
                host.learned_action_consistency_snapshot().unwrap(),
                *expected
            );
        }
        let bytes = root.files();
        assert_eq!(host.promote_credibility(0, &request).unwrap(), receipt);
        assert_eq!(root.files(), bytes);

        let (host, _) = recover(&root, host, &selected_profile, &config, Some(joint(71)));
        assert_eq!(
            host.credibility_promotion(request.operation).unwrap(),
            &receipt
        );
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert!(host.learned_generation_inspection().unwrap().paused);
        assert_eq!(
            host.inspect().control.ledger.charged,
            before.control.ledger.charged
        );
        evidence.journal_revision = host.revision();
        assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
        if let Some(expected) = learned.as_mut() {
            expected.consistency.journal_revision = host.revision();
            assert_eq!(
                host.learned_action_consistency_snapshot().unwrap(),
                *expected
            );
        }
    }
}
