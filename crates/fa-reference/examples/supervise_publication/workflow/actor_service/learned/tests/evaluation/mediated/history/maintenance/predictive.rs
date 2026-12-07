//! Predictive maintenance retains both original history and source custody.
//! The next source documents are absent throughout this offline operation.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    RecoveryReserve,
    observed::{
        decoder::learned::FileLearnedRecoveryStatus,
        guarded::evaluation::andon::learned::predictive::FileAndonPredictor,
    },
};

fn recovered_predictive(root: &Root, original: &mut Historical, input: &Archives) -> FileOversight {
    original.loaded.recovery_anchor = Some(archive::load(&input.history).unwrap());
    original.loaded.anchor_output = None;
    original.loaded.topology = None;
    let path = topology_profile(root, input, None, 99, "predictive-maintenance-inspection");
    custody::admit(
        &original.config,
        &mut original.loaded,
        Some(&path),
        custody::Mode::Historical,
    )
    .unwrap();
    let settings = andon_settings::Settings::read(&root.0.join("andon.json")).unwrap();
    let mut expected = FileAndonRecoveryRequirements::new(
        recovery::requirements(&original.config, &original.loaded),
        settings.config.clone(),
        settings.windows.clone(),
        original.evaluation_revision,
    )
    .unwrap();
    if let Some(joint) = settings.joint {
        expected = expected.require_joint(joint).unwrap();
    }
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
    let history = custody::history(&original.loaded).unwrap().unwrap();
    let mut cursor = FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
        &original.config.store, original.config.profile.clone(), &expected, &history.requirement,
        &settings.protocol, &prediction, &original.loaded.generation,
        original.loaded.recovery_anchor.as_ref().unwrap(),
    ).unwrap().require_recovery_reserve(RecoveryReserve::terminal()).unwrap();
    while cursor.progress().status == FileLearnedRecoveryStatus::Replaying {
        cursor
            .advance(cursor.progress().replayed_events, 1)
            .unwrap();
    }
    assert_eq!(cursor.progress().status, FileLearnedRecoveryStatus::Ready);
    let (host, roles) = cursor.finish().unwrap();
    assert!(roles.consistency_observer.is_some() && roles.evaluator.is_some());
    host
}

#[test]
fn offline_predictive_windows_retain_the_exact_paired_source_cut_and_original_samples() {
    for owned in [false, true] {
        for joint in [false, true] {
            let root = Root::new();
            let mut original = prepared_kind(&root, joint, true, Some(owned));
            let before = original.pair.read();
            let output = Archives::named(&root, "predictive-maintenance");
            let args = maintenance_args(&root, &original, &output, "predictive-maintenance");
            let history_bytes = fs::read(&original.pair.history).unwrap();
            let source_bytes = fs::read(&original.pair.source).unwrap();
            remove_live_inputs(&root);
            let mut bytes = Vec::new();
            let result = maintenance::command_with_elapsed(
                &args,
                &mut bytes,
                &mut || Duration::ZERO,
                &mut || panic!("predictive source maintenance read a clock"),
            );
            assert!(result.is_ok(), "{result:?}");
            let report = strict_json::parse(&bytes, KNOWLEDGE_JSON_LIMITS).unwrap();
            assert_eq!(field(&report, &["outcome"]).as_str(), Some("applied"));
            assert_eq!(
                field(&report, &["history_anchor_retained"]).as_bool(),
                Some(true)
            );
            assert_eq!(
                field(&report, &["topology_checkpoint_retained"]).as_bool(),
                Some(true)
            );
            assert_eq!(field(&report, &["paused"]).as_bool(), Some(true));
            assert_eq!(
                number(&report, &["journal_revision"]),
                original.snapshot.revision + 2
            );
            assert_eq!(
                number(&report, &["source_checkpoint_revision"]),
                original.snapshot.revision + 2
            );
            assert_eq!(
                number(&report, &["sampled_draws"]),
                original.numerical.numerical.sampled_draws
            );
            assert_eq!(
                number(&report, &["evaluation_revision"]),
                original.evaluation_revision
            );
            let saved = output.read();
            assert_pair(&before, &saved);
            assert_eq!(
                saved.history_anchor(),
                &archive::load(&output.history).unwrap()
            );
            assert_eq!(fs::read(&original.pair.history).unwrap(), history_bytes);
            assert_eq!(fs::read(&original.pair.source).unwrap(), source_bytes);

            let accounting = root.0.join("andon.json");
            let content = fs::read_to_string(&accounting).unwrap().replace(
                "\"current_windows\": [",
                "\"current_windows\": [{\"window\":3,\"start\":0,\"end\":100,\"false_stops_allowed\":1,\"cost_per_stop\":11},",
            );
            fs::write(&accounting, content).unwrap();
            let host = recovered_predictive(&root, &mut original, &output);
            assert_eq!(
                host.andon_ledger().unwrap().windows()[&3]
                    .budget
                    .cost_per_stop,
                11
            );
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                original.numerical.numerical
            );
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(host.request_status(1).unwrap(), original.request);
            assert_eq!(host.inspect().executions, original.snapshot.executions);
            assert_eq!(host.inspect().payload, original.snapshot.payload);
            assert_eq!(
                host.inspect().control.ledger.charged,
                original.snapshot.control.ledger.charged
            );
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
            assert!(!host.mediation_snapshot().unwrap().available);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            assert_offline(&root, &original);
        }
    }
}
