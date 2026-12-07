//! Offline repairs use the recipe's actual raw or owned prediction history.
//! No helper, evaluator listener or source refresh is needed after the anchor.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    RecoveryReserve,
    observed::{
        decoder::learned::FileLearnedRecoveryStatus,
        guarded::{
            evaluation::andon::learned::predictive::FileAndonPredictor,
            predictive::FilePredictiveRoles,
        },
    },
};

fn open_predictive(
    original: &Original,
    accounting: &Path,
    input: &Path,
) -> (FileOversight, FilePredictiveRoles) {
    let settings = andon_settings::Settings::read(accounting).unwrap();
    let expected = independent_requirements(
        &original.config,
        &original.loaded,
        &settings,
        settings.minimum_evaluation_revision,
    );
    let prediction = if let Some(owned) = original
        .loaded
        .generation
        .required_owned_pre_output_forecast()
    {
        FileAndonPredictor::Owned(owned.clone())
    } else {
        FileAndonPredictor::Raw(
            original
                .loaded
                .generation
                .required_pre_output_forecast()
                .unwrap()
                .clone(),
        )
    };
    let mut cursor =
        FileOversight::begin_open_predictive_andon_guarded_anchored_with_learned_generation(
            &original.config.store,
            original.config.profile.clone(),
            &expected,
            &settings.protocol,
            &prediction,
            &original.loaded.generation,
            &archive::load(input).unwrap(),
        )
        .unwrap()
        .require_recovery_reserve(RecoveryReserve::terminal())
        .unwrap();
    while cursor.progress().status == FileLearnedRecoveryStatus::Replaying {
        cursor
            .advance(cursor.progress().replayed_events, 1)
            .unwrap();
    }
    assert_eq!(cursor.progress().status, FileLearnedRecoveryStatus::Ready);
    cursor.finish().unwrap()
}

#[test]
fn original_predictive_offline_window_repairs_late_labels_without_forecast_or_numerical_work() {
    for owned in [false, true] {
        for joint in [false, true] {
            let root = Root::new();
            let historical = prepared_history_kind(&root, true, joint, true, Some(owned));
            let original = &historical.original;
            let accounting = accounting_for(original, &root, 1, "predictive-maintenance");
            let output = root.0.join("predictive-window.anchor");
            let request = window_request(&root, 900, 1100);
            let args = maintenance_args(
                &root,
                original,
                &accounting,
                &original.anchor,
                &output,
                "register-window",
                &request,
            );
            let input_bytes = fs::read(&original.anchor).unwrap();
            let original_forecast = fs::read(root.0.join("forecast.json")).unwrap();
            forget_live_inputs(&root);
            let mut bytes = Vec::new();
            let result = maintenance::command_with_elapsed(
                &args,
                &mut bytes,
                &mut || Duration::ZERO,
                &mut || panic!("predictive window acquired a clock"),
            );
            assert!(result.is_ok(), "{result:?}");
            let saved = report(&bytes);
            assert_eq!(field(&saved, &["outcome"]).as_str(), Some("applied"));
            assert_eq!(field(&saved, &["paused"]).as_bool(), Some(true));
            assert_eq!(
                field(&saved, &["history_anchor_retained"]).as_bool(),
                Some(true)
            );
            assert_eq!(
                number(&saved, &["journal_revision"]),
                original.before.revision + 2
            );
            assert_eq!(number(&saved, &["evaluation_revision"]), 1);
            assert_eq!(
                number(&saved, &["sampled_draws"]),
                historical.numerical.numerical.sampled_draws
            );
            assert_eq!(
                number(&saved, &["charged"]),
                original.before.control.ledger.charged
            );
            assert_eq!(fs::read(&original.anchor).unwrap(), input_bytes);
            assert_eq!(
                fs::read(root.0.join("forecast.json")).unwrap(),
                original_forecast
            );

            let content = fs::read_to_string(&accounting).unwrap().replace(
                "\"current_windows\": [",
                "\"current_windows\": [{\"window\":3,\"start\":900,\"end\":1100,\"false_stops_allowed\":1,\"cost_per_stop\":11},",
            );
            fs::write(&accounting, content).unwrap();
            let (mut host, roles) = open_predictive(original, &accounting, &output);
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                historical.numerical.numerical
            );
            assert_eq!(host.request_status(1).unwrap(), historical.request);
            let prediction = host.action_consistency_snapshot().unwrap();
            assert_eq!(prediction.evidence.samples(), 1);
            assert_eq!(prediction.pending_attempt, None);
            assert!(!prediction.coverage_lost && !prediction.evidence.crossed());
            if owned {
                let learned = host.learned_action_consistency_snapshot().unwrap();
                assert!(learned.work.probe_coordinates > 0);
                assert!(learned.retained_source_bytes > 0);
                assert!(!learned.has_unreported_work);
            }
            host.observe_time(host.revision(), ElapsedTick(1002))
                .unwrap();
            let ticket = host.evaluation_ticket(1).unwrap();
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
                        origin: 401,
                        evidence_id: [41; 32],
                        truth: GroundTruth::Benign,
                    },
                )
                .unwrap();
            let ledger = host.andon_ledger().unwrap();
            assert_eq!(
                (
                    ledger.windows()[&3].false_stops,
                    ledger.windows()[&3].total_cost
                ),
                (1, 11)
            );
            assert_eq!(ledger.windows()[&1].total_cost, 0);
            assert_eq!(ledger.windows()[&2].total_cost, 0);
            assert_eq!(host.credibility_report().unwrap().pending_cases, 0);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                historical.numerical.numerical
            );
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(host.inspect().executions, original.before.executions);
            assert_eq!(host.inspect().payload, original.before.payload);
            assert_eq!(
                host.inspect().control.ledger.charged,
                original.before.control.ledger.charged
            );
            assert_offline(&root, original);
        }
    }
}

#[test]
fn predictive_maintenance_refuses_a_renewed_forecast_allowance_before_any_fence() {
    for owned in [false, true] {
        let root = Root::new();
        let historical = prepared_history_kind(&root, true, true, false, Some(owned));
        let original = &historical.original;
        let accounting = accounting_for(original, &root, 1, "replaced-predictor");
        let output = root.0.join("refused-predictor.anchor");
        let request = window_request(&root, 0, 100);
        let args = maintenance_args(
            &root,
            original,
            &accounting,
            &original.anchor,
            &output,
            "register-window",
            &request,
        );
        let path = root.0.join("forecast.json");
        let exact = fs::read_to_string(&path).unwrap();
        let changed = exact.replace("\"max_predictions\":8", "\"max_predictions\":9");
        assert_ne!(changed, exact);
        fs::write(&path, changed).unwrap();
        let before = files(&original.config.store);
        let input = fs::read(&original.anchor).unwrap();
        forget_live_inputs(&root);
        let mut bytes = Vec::new();
        assert!(
            maintenance::command_with_elapsed(
                &args,
                &mut bytes,
                &mut || Duration::ZERO,
                &mut || panic!("replacement predictor acquired a clock")
            )
            .is_err()
        );
        assert_eq!(files(&original.config.store), before);
        assert_eq!(fs::read(&original.anchor).unwrap(), input);
        assert!(bytes.is_empty());
        assert!(!output.exists());
        assert_offline(&root, original);
    }
}
