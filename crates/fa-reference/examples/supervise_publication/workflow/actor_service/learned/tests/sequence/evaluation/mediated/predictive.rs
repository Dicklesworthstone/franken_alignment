//! Resident forecasts, source custody and independent labels retain one lifetime.
use super::*;
use crate::workflow::actor_service::learned::topology as custody;
use fa_reference::action::consequence::delivery::persistent::{
    RecoveryReserve,
    observed::{
        decoder::learned::FileLearnedRecoveryStatus,
        guarded::evaluation::andon::{
            FileAndonRecoveryRequirements, learned::predictive::FileAndonPredictor,
        },
    },
};

#[test]
fn predictive_mediated_resident_messages_and_anchored_finish_keep_original_work_and_roles() {
    for owned in [false, true] {
        let root = Root::new();
        let (config, paths, entries) = selected(&root, Some(owned), Some(3));
        let reader = Reader::new(&root, &paths[0]);
        let source = topology::creation_profile(&root, false);
        let accounting = joint_accounting_file(&root);
        let child = EvaluatorChild::start(&root, "messages");
        let peer = peer_file(&root, &entries[0].actor, child.0.id());
        let mut args = inputs(&root, &config, &paths[..2], &entries[..2]);
        let first_history = root.0.join("messages.anchor");
        let output = args
            .iter()
            .position(|arg| arg == "--retain-history-anchor")
            .unwrap()
            + 1;
        args[output] = first_history.display().to_string();
        select(&mut args, &accounting, &peer, &source);

        let approve = Some(ReviewDecision::Approve);
        let mut peers = Peers::new(&root, &config, &entries);
        run(&root, &args, &mut peers, [approve, approve, None], child);
        assert_eq!(peers.seen_human, [true, true, false]);
        assert_eq!(peers.seen_actor, [true, true, false]);
        let (responses, packets) = peers.join();
        assert!(
            responses[..2]
                .iter()
                .all(|r| confirmed(r.as_ref().unwrap()))
        );
        let first = packets[0].as_ref().unwrap();
        let second = packets[1].as_ref().unwrap();
        assert_ne!(first.binding().session, second.binding().session);
        let epoch = first.action().spec().policy_epoch;
        assert_eq!(epoch, second.action().spec().policy_epoch);
        let published = reader.snapshot();
        assert_eq!(published.executions, 2);
        assert_eq!(published.payload, b"AA");
        assert_eq!(
            published.control.ledger.charged,
            first.action().spec().units + second.action().spec().units
        );
        let previous = topology::checkpoint(&root, 1);
        assert!(previous.available());
        assert_eq!(
            previous.history_anchor(),
            &archive::load(&first_history).unwrap()
        );
        assert_eq!(published.revision, previous.history_anchor().revision());
        let labels = read_json(&root.0.join("receipt-messages.json"));
        assert!(
            previous.history_anchor().revision() >= number(&labels, &["after", "journal_revision"])
        );
        assert!(previous.work().checks >= 4);
        let saved_history = fs::read(&first_history).unwrap();
        let saved_source = fs::read(root.0.join("source-1.bin")).unwrap();

        evidence(&root, &config, 2, true, false);
        let continuation = topology::continuation_profile(&root, &previous, 1);
        let minimum = number(&labels, &["after", "evaluation_revision"]);
        let current = fs::read_to_string(&accounting).unwrap();
        let exact = current.replace(
            "\"minimum_evaluation_revision\": 0",
            &format!("\"minimum_evaluation_revision\": {minimum}"),
        );
        assert_ne!(exact, current);
        // The final evaluator deletes the model files before it labels anything.
        // The historical reading at the end needs this recipe, so load it first.
        let mut loaded = recipe::load(&paths[2], &reader.config, false).unwrap();
        let child = EvaluatorChild::start(&root, "final");
        let peer = peer_file(&root, &entries[2].actor, child.0.id());
        let mut args = inputs(&root, &config, &paths[2..], &entries[2..]);
        args.extend([
            "--after-message".into(),
            "2".into(),
            "--history-anchor".into(),
            first_history.display().to_string(),
        ]);
        select(&mut args, &accounting, &peer, &continuation);

        // Changing only the independent joint policy must refuse before the Fence.
        let changed = exact.replace("\"id\": 71", "\"id\": 72");
        assert_ne!(changed, exact);
        fs::write(&accounting, changed).unwrap();
        let canonical = config.store.join("delivery.bin");
        let bytes = fs::read(&canonical).unwrap();
        assert!(resident::command_with_clock(&args, None, crate::workflow::clock).is_err());
        assert_eq!(fs::read(&canonical).unwrap(), bytes);
        assert!(!root.0.join("source-2.bin").exists());
        assert!(!root.0.join("final.anchor").exists());
        quiescent(&root);
        fs::write(&accounting, exact).unwrap();

        let mut peers = Peers::new(&root, &config, &entries);
        run(&root, &args, &mut peers, [None, None, approve], child);
        assert_eq!(peers.seen_human, [false, false, true]);
        assert_eq!(peers.seen_actor, [false, false, true]);
        let (responses, packets) = peers.join();
        assert!(confirmed(responses[2].as_ref().unwrap()));
        let packet = packets[2].as_ref().unwrap();
        let frame = ReleaseFrame::decode(&packet.action().spec().payload).unwrap();
        assert!(frame.is_finish());
        assert_eq!(frame.prior_messages(), &["A", "A"]);
        assert!(packet.action().spec().policy_epoch > epoch);
        let finished = reader.snapshot();
        assert_eq!(finished.executions, 3);
        assert_eq!(finished.payload, b"AA");
        assert_eq!(
            finished.control.ledger.charged,
            published.control.ledger.charged + packet.action().spec().units
        );
        assert_eq!(finished.control.ledger.reserved, 0);
        let saved = topology::checkpoint(&root, 2);
        assert_eq!(
            saved.history_anchor(),
            &archive::load(&root.0.join("final.anchor")).unwrap()
        );
        assert_eq!(saved.history_anchor().revision(), finished.revision);
        assert!(saved.available());
        assert!(saved.work().checks > previous.work().checks);
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert!(saved.last_operation() > previous.last_operation());
        assert_eq!(saved.expected().graph().spec().generation, 2);
        let final_label = read_json(&root.0.join("receipt-final.json"));
        assert!(number(&final_label, &["after", "evaluation_revision"]) > minimum);
        assert!(
            saved.history_anchor().revision()
                >= number(&final_label, &["after", "journal_revision"])
        );
        assert_eq!(fs::read(&first_history).unwrap(), saved_history);
        assert_eq!(fs::read(root.0.join("source-1.bin")).unwrap(), saved_source);
        quiescent(&root);

        // A separate exact historical cursor verifies all three original custodians.
        // Its Fence does not renew numerical work, forecasts, labels or source checks.
        loaded.recovery_anchor = Some(archive::load(&root.0.join("final.anchor")).unwrap());
        loaded.anchor_output = None;
        loaded.topology = None;
        let historical = root.0.join("historical-source.json");
        fs::write(&historical, format!(
            r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":"{}","inventory_path":"{}"}},"next":{{"topology_path":"{}","inventory_path":"{}"}},"operation":{},"source_checkpoint":"{}"}}"#,
            root.0.join("initial.json").display(), root.0.join("initial-inventory.json").display(),
            root.0.join("unused-live.json").display(), root.0.join("unused-inventory.json").display(),
            saved.last_operation() + 1, root.0.join("source-2.bin").display(),
        )).unwrap();
        custody::admit(
            &reader.config,
            &mut loaded,
            Some(&historical),
            custody::Mode::Historical,
        )
        .unwrap();
        let settings = andon_settings::Settings::read(&accounting).unwrap();
        let expected = FileAndonRecoveryRequirements::new(
            recovery::requirements(&reader.config, &loaded),
            settings.config.clone(),
            settings.windows.clone(),
            number(&final_label, &["after", "evaluation_revision"]),
        )
        .unwrap()
        .require_joint(settings.joint.unwrap())
        .unwrap();
        let required =
            if let Some(prediction) = loaded.generation.required_owned_pre_output_forecast() {
                FileAndonPredictor::Owned(prediction.clone())
            } else {
                FileAndonPredictor::Raw(
                    loaded
                        .generation
                        .required_pre_output_forecast()
                        .unwrap()
                        .clone(),
                )
            };
        let history = custody::history(&loaded).unwrap().unwrap();
        let mut cursor =
            FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
                &reader.config.store, reader.config.profile.clone(), &expected, &history.requirement,
                &settings.protocol, &required, &loaded.generation,
                loaded.recovery_anchor.as_ref().unwrap(),
            ).unwrap().require_recovery_reserve(RecoveryReserve::terminal()).unwrap();
        while cursor.progress().status == FileLearnedRecoveryStatus::Replaying {
            cursor
                .advance(cursor.progress().replayed_events, 1)
                .unwrap();
        }
        assert_eq!(cursor.progress().status, FileLearnedRecoveryStatus::Ready);
        let (host, roles) = cursor.finish().unwrap();
        assert!(roles.consistency_observer.is_some() && roles.evaluator.is_some());
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
        assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
        let prediction = host.action_consistency_snapshot().unwrap();
        assert_eq!(prediction.evidence.samples(), 3);
        assert_eq!(prediction.pending_attempt, None);
        assert!(!prediction.coverage_lost && !prediction.evidence.crossed());
        if owned {
            let learned = host.learned_action_consistency_snapshot().unwrap();
            assert!(learned.work.probe_coordinates > 0);
            assert!(!learned.has_unreported_work);
        }
        assert_eq!(host.inspect().executions, 3);
        assert_eq!(
            host.inspect().control.ledger.charged,
            finished.control.ledger.charged
        );
        // Each evaluator process labelled one case: the second message, then finish.
        assert_eq!(host.credibility_report().unwrap().benign_origins, 2);
        // Nobody labelled the first message; that case stays open and visible.
        assert_eq!(host.credibility_report().unwrap().pending_cases, 1);
        assert!(host.stream_snapshot().unwrap().confirmed.finished());
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert!(!root.0.join("unused-live.json").exists());
        assert!(!root.0.join("unused-inventory.json").exists());
    }
}
