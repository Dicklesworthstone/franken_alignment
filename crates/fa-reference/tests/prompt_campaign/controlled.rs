//! Three registered controls run the original decoder, not fabricated outcomes.
use super::*;
use fa_reference::action::consequence::activation::tensor::kv::decoder::sampling::monitored::MAX_GENERATION_TOKENS;
use fa_reference::action::consequence::activation::tensor::kv::decoder::experiment::prompt::campaign::controlled::{
    ControlledPromptBudget, ControlledPromptCampaign, PromptControl, PromptControlRole,
    PromptControls,
};

fn controls() -> PromptControls {
    PromptControls {
        sham: PromptControl {
            intervention: 10,
            edit: PromptEdit {
                start: 0,
                expected: vec![0],
                replacement: vec![0],
            },
        },
        irrelevant: PromptControl {
            intervention: 11,
            edit: PromptEdit {
                start: 0,
                expected: vec![0],
                replacement: vec![2],
            },
        },
    }
}

fn begin(plan: &PromptIntervention) -> ControlledPromptCampaign {
    plan.begin_controlled_campaign(
        90,
        controls(),
        vec![0, 17, u64::MAX],
        vec![2],
        ControlledPromptBudget::default(),
    )
    .unwrap()
}

#[test]
fn all_three_roles_match_independent_original_generators_and_charge_repeated_baselines() {
    let model = fixture::model();
    let treatment = plan(&model, 0, 3, 2);
    let mut campaign = begin(&treatment);
    let initial = campaign.progress();
    assert_eq!(initial.declared_trials_per_role, 3);
    assert_eq!(initial.declared_pair_trials, 9);
    assert_eq!(initial.unstarted_pair_trials, 9);
    assert_eq!(initial.active_role, Some(PromptControlRole::Treatment));
    let finished = campaign.run_to_stop().unwrap();
    assert_eq!(finished.status, PromptCampaignStatus::Finished);
    assert_eq!(finished.completed_roles, 3);
    assert_eq!(finished.recorded_pair_trials, 9);
    assert_eq!(finished.unstarted_pair_trials, 0);
    assert_eq!(finished.active_role, None);
    let mut positions = 0;
    let mut products = 0;
    let mut scores = 0;
    let mut queries = 0;
    for role in PromptControlRole::ALL {
        let run = campaign.role(role);
        let registered = run.plan();
        assert_eq!(registered.config().stream, 21);
        assert_eq!(registered.config().evaluation_origin, 201);
        assert_eq!(run.seeds(), &[0, 17, u64::MAX]);
        assert_eq!(run.question(), &[2]);
        let reservation = run.reservation();
        positions += reservation.positions;
        products += reservation.decoder_products;
        scores += reservation.vocabulary_scores;
        queries += reservation.outcome_comparisons;
        for row in run.trials() {
            assert_eq!(row.disposition(), TrialDisposition::Observed);
            let report = row.comparison().unwrap();
            let (left, right) = row.outcomes().unwrap();
            for (spec, observed, arm) in [
                (&registered.config().original, left, report.baseline),
                (registered.treated_spec(), right, report.treated),
            ] {
                let mut sampling = spec.sampling().clone();
                sampling.seed = row.seed();
                let spec = GenerationSpec::new(
                    spec.prompt().to_vec(),
                    spec.max_new_tokens(),
                    spec.stop_tokens().clone(),
                    sampling,
                )
                .unwrap();
                let config = registered.config();
                let mut oracle = model
                    .monitored_generation_with_telemetry(
                        config.stream,
                        config.evaluation_origin,
                        spec,
                        config.policy.clone(),
                        config.generation,
                        config.telemetry,
                    )
                    .unwrap();
                oracle.run_to_stop().unwrap();
                assert_eq!(
                    observed,
                    independent_outcome(oracle.generated_tokens(), run.question(), oracle.status())
                );
                assert_eq!(arm.numerical, oracle.work());
                assert_eq!(arm.telemetry, oracle.telemetry_work());
                assert_eq!(arm.status, oracle.status());
                assert!(arm.numerical.accepted_decoder.attention_products > 0);
            }
            if role == PromptControlRole::Sham {
                assert_eq!(left, right);
                assert_eq!(report.baseline, report.treated);
            }
        }
    }
    let reservation = campaign.reservation();
    assert_eq!(reservation.positions, positions);
    assert_eq!(reservation.decoder_products, products);
    assert_eq!(reservation.vocabulary_scores, scores);
    assert_eq!(reservation.outcome_comparisons, queries);
    let sham = campaign.role(PromptControlRole::Sham).presence_difference();
    assert_eq!(
        (sham.lower_count, sham.upper_count, sham.declared_trials),
        (0, 0, 3)
    );
    assert_eq!(campaign.run_to_stop().unwrap(), finished);
    assert_eq!(treatment.config().original.sampling().seed, 999);
}

#[test]
fn real_treatment_effect_and_identity_sham_remain_distinct_despite_shared_seeds() {
    let model = fixture::model();
    let treatment = plan(&model, 0, 1, 1);
    let mut campaign = begin(&treatment);
    campaign.run_to_stop().unwrap();
    let treatment = campaign.role(PromptControlRole::Treatment);
    let sham = campaign.role(PromptControlRole::Sham);
    assert_eq!(
        treatment
            .progress()
            .outcomes
            .count(OutcomeClass::Present, OutcomeClass::Absent),
        3
    );
    let effect = treatment.presence_difference();
    assert_eq!(
        (
            effect.lower_count,
            effect.upper_count,
            effect.declared_trials
        ),
        (-3, -3, 3)
    );
    assert_eq!(
        sham.progress()
            .outcomes
            .count(OutcomeClass::Present, OutcomeClass::Present),
        3
    );
    assert_eq!(sham.presence_difference().lower_count, 0);
    // The control label does not assert that a changed source has no effect.
    // Every control retains its measured outcomes instead of being hard-coded quiet.
    assert_eq!(
        campaign
            .role(PromptControlRole::Irrelevant)
            .progress()
            .outcomes
            .observed_pairs(),
        3
    );
}

#[test]
fn complete_three_role_reservations_have_exact_and_one_short_boundaries() {
    let model = fixture::model();
    let treatment = plan(&model, 0, 3, 2);
    let exact = treatment
        .estimate_controlled_campaign(&controls(), 3, 1)
        .unwrap();
    treatment
        .begin_controlled_campaign(90, controls(), vec![0, 17, 29], vec![2], exact)
        .unwrap()
        .run_to_stop()
        .unwrap();
    for short in [
        ControlledPromptBudget {
            trials_per_role: exact.trials_per_role - 1,
            ..exact
        },
        ControlledPromptBudget {
            positions: exact.positions - 1,
            ..exact
        },
        ControlledPromptBudget {
            decoder_products: exact.decoder_products - 1,
            ..exact
        },
        ControlledPromptBudget {
            vocabulary_scores: exact.vocabulary_scores - 1,
            ..exact
        },
        ControlledPromptBudget {
            outcome_comparisons: exact.outcome_comparisons - 1,
            ..exact
        },
    ] {
        assert!(matches!(
            treatment.begin_controlled_campaign(90, controls(), vec![0, 17, 29], vec![2], short),
            Err(Error::Limit)
        ));
    }
    let maximum = ControlledPromptBudget::default();
    assert!(matches!(
        treatment.begin_controlled_campaign(
            90,
            controls(),
            vec![0, 17, 29],
            vec![2],
            ControlledPromptBudget {
                positions: maximum.positions + 1,
                ..maximum
            }
        ),
        Err(Error::Limit)
    ));
    // Paying for the treatment alone does not acquire either control's baseline.
    let one = treatment.estimate_campaign(3, 1).unwrap();
    assert!(exact.positions > one.positions);
    assert!(exact.decoder_products > one.decoder_products);
    assert!(matches!(
        treatment.begin_controlled_campaign(
            90,
            controls(),
            vec![0, 17, 29],
            vec![2],
            ControlledPromptBudget {
                positions: one.positions,
                ..exact
            }
        ),
        Err(Error::Limit)
    ));
}

#[test]
fn controls_require_original_preimages_identity_sham_and_distinct_changed_prompts() {
    let model = fixture::model();
    let treatment = plan(&model, 0, 1, 1);
    let maximum = ControlledPromptBudget::default();
    for variant in 0..8 {
        let mut selected = controls();
        let expected = match variant {
            0 => {
                selected.sham.intervention = 0;
                Error::InvalidInput
            }
            1 => {
                selected.sham.intervention = treatment.id();
                Error::Duplicate
            }
            2 => {
                selected.irrelevant.intervention = selected.sham.intervention;
                Error::Duplicate
            }
            3 => {
                selected.sham.edit.replacement = vec![2];
                Error::Binding
            }
            4 => {
                selected.sham.edit.expected = vec![2];
                selected.sham.edit.replacement = vec![2];
                Error::Binding
            }
            5 => {
                selected.irrelevant.edit.replacement = vec![0];
                Error::Binding
            }
            6 => {
                selected.irrelevant.edit.replacement = vec![1];
                Error::Duplicate
            }
            _ => {
                selected.irrelevant.edit.expected = vec![2];
                Error::Binding
            }
        };
        assert!(matches!(
            treatment.begin_controlled_campaign(90, selected, vec![0], vec![2], maximum),
            Err(error) if error == expected
        ));
    }
    assert!(matches!(
        treatment.begin_controlled_campaign(90, controls(), vec![7, 7], vec![2], maximum),
        Err(Error::Duplicate)
    ));
    assert!(matches!(
        treatment.begin_controlled_campaign(90, controls(), vec![], vec![2], maximum),
        Err(Error::InvalidInput)
    ));
    assert!(matches!(
        treatment.begin_controlled_campaign(90, controls(), vec![7], vec![99], maximum),
        Err(Error::InvalidInput)
    ));
    let mut oversized = controls();
    oversized.irrelevant.edit.replacement = vec![2; MAX_GENERATION_TOKENS + 1];
    assert!(matches!(
        treatment.begin_controlled_campaign(90, oversized, vec![7], vec![2], maximum),
        Err(Error::Limit)
    ));
    begin(&treatment).run_to_stop().unwrap();
}

#[test]
fn every_cancellation_cut_keeps_completed_roles_and_all_unstarted_seed_slots() {
    let model = fixture::model();
    let treatment = plan(&model, 0, 3, 2);
    let total = begin(&treatment).run_to_stop().unwrap().revision;
    let mut saw_later_role = false;
    let mut saw_interrupted = false;
    for cut in 0..total {
        let mut campaign = begin(&treatment);
        for _ in 0..cut {
            campaign.advance(campaign.progress().revision).unwrap();
        }
        let before = campaign.progress();
        let before_roles: Vec<_> = PromptControlRole::ALL
            .into_iter()
            .map(|role| campaign.role(role).progress())
            .collect();
        assert_eq!(campaign.advance(before.revision + 1), Err(Error::Stale));
        assert_eq!(campaign.cancel(before.revision + 1), Err(Error::Stale));
        assert_eq!(campaign.progress(), before);
        let cancelled = campaign.cancel(before.revision).unwrap();
        assert_eq!(cancelled.status, PromptCampaignStatus::Cancelled);
        assert_eq!(cancelled.declared_pair_trials, 9);
        assert_eq!(cancelled.started_pair_trials, before.started_pair_trials);
        assert_eq!(
            cancelled.unstarted_pair_trials,
            before.unstarted_pair_trials
        );
        assert_eq!(
            cancelled.declared_pair_trials,
            cancelled.started_pair_trials + cancelled.unstarted_pair_trials
        );
        assert_eq!(
            cancelled.started_pair_trials,
            cancelled.recorded_pair_trials + cancelled.unrecorded_started_pair_trials
        );
        assert_eq!(cancelled.unrecorded_started_pair_trials, 0);
        for (role, old) in PromptControlRole::ALL.into_iter().zip(before_roles) {
            let run = campaign.role(role);
            let after = run.progress();
            assert_eq!(after.declared_trials, 3);
            assert_eq!(after.outcomes, old.outcomes);
            if old.status == PromptCampaignStatus::Finished {
                assert_eq!(after, old);
                saw_later_role = true;
            } else {
                assert_eq!(after.status, PromptCampaignStatus::Cancelled);
            }
            for row in run.trials() {
                if let TrialDisposition::Interrupted(Error::Incomplete) = row.disposition() {
                    assert!(row.outcomes().is_none());
                    assert!(row.comparison().unwrap().baseline.numerical.admitted_tokens > 0);
                    saw_interrupted = true;
                }
            }
            if after.started_trials == 0 {
                let difference = run.presence_difference();
                assert_eq!((difference.lower_count, difference.upper_count), (-3, 3));
            }
        }
        assert_eq!(campaign.advance(cancelled.revision), Err(Error::WrongState));
        assert_eq!(campaign.run_to_stop().unwrap(), cancelled);
    }
    assert!(saw_later_role && saw_interrupted);
}

#[test]
fn original_missing_audits_and_constructor_failures_keep_every_control_denominator() {
    let model = fixture::model();
    let initial = plan(&model, 0, 3, 2);
    for admission_failure in [false, true] {
        let mut config = initial.config().clone();
        if admission_failure {
            config.generation.decoder_products = 0;
        } else {
            config.telemetry.source_check_values = 0;
        }
        let treatment = model
            .prompt_intervention(9, config, initial.edit().clone())
            .unwrap();
        let mut campaign = begin(&treatment);
        let end = campaign.run_to_stop().unwrap();
        assert_eq!(end.status, PromptCampaignStatus::Finished);
        assert_eq!(end.recorded_pair_trials, 9);
        for role in PromptControlRole::ALL {
            let run = campaign.role(role);
            let progress = run.progress();
            assert_eq!(progress.recorded_trials, 3);
            assert_eq!(
                progress.admission_failures,
                if admission_failure { 3 } else { 0 }
            );
            assert_eq!(
                progress
                    .outcomes
                    .count(OutcomeClass::Absent, OutcomeClass::Absent),
                0
            );
            let difference = run.presence_difference();
            assert_eq!(
                (
                    difference.lower_count,
                    difference.upper_count,
                    difference.declared_trials
                ),
                (-3, 3, 3)
            );
            for trial in run.trials() {
                if admission_failure {
                    assert_eq!(
                        trial.disposition(),
                        TrialDisposition::AdmissionFailed(Error::Limit)
                    );
                    assert!(trial.outcomes().is_none());
                } else {
                    let censored = TokenObservation::Censored {
                        stopped: GenerationStatus::Failed(Error::Limit),
                    };
                    assert_eq!(trial.outcomes(), Some((censored, censored)));
                    assert!(
                        !trial
                            .comparison()
                            .unwrap()
                            .baseline
                            .all_attempted_telemetry_reported
                    );
                }
            }
        }
    }
}
