//! A live recovery selection must capture a new original checkpoint. A saved
//! ID or a crossed boundary is never adopted as a fresh reset opportunity.
use super::*;

#[test]
fn recovered_reset_refuses_historical_checkpoint_ids_and_crossed_cuts_but_retains_the_fence() {
    for captured in [false, true] {
        let root = Root::new();
        let (config, paths, entries, input, before) = prepared(&root, captured);
        let input_bytes = fs::read(&input).unwrap();
        settings(
            &root,
            &entries[1].actor,
            std::process::id().checked_add(10_000).unwrap(),
        );
        let mut args = arguments(&root, &config, &paths, &entries, &input);
        let expected = if captured {
            let at = args
                .iter()
                .position(|arg| arg == "--after-message")
                .unwrap();
            args.drain(at..at + 2);
            args.push("--continue-generation".into());
            "checkpoint ID already exists"
        } else {
            fs::write(
                root.0.join("recovered-reset-checkpoint.json"),
                br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"2","expected_position":"3","expected_sampled_draws":"1"}"#,
            )
            .unwrap();
            "checkpoint boundary has already been crossed"
        };
        let mut retained = reader(&root, &paths[1]);
        fs::remove_file(config.source.path()).unwrap();
        let error = resident::command_with_clock(&args, None, || ElapsedTick(1000)).unwrap_err();
        assert!(error.contains(expected), "captured={captured}: {error}");
        let after = retained.snapshot();
        assert_eq!(
            after.revision,
            before.revision + 1,
            "only the original recovery Fence was acknowledged"
        );
        assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch + 1);
        assert_eq!(after.executions, before.executions);
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(after.control.ledger.reserved, 0);
        assert_eq!(after.payload, before.payload);
        assert_eq!(fs::read(&input).unwrap(), input_bytes);
        assert!(
            !config.source.path().exists(),
            "refusal cannot recreate or refresh missing evidence"
        );
        let saved = anchors::load(&root.0.join("final.anchor")).unwrap();
        assert_eq!(saved.revision(), after.revision);
        retained.loaded.recovery_anchor = Some(saved);
        let (host, _, _, _) = recovery::open_selected(&retained.config, &retained.loaded).unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
        assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
        assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
        assert_eq!(host.learned_stream_checkpoint(CHECKPOINT).is_ok(), captured);
        assert_eq!(host.current_policy().unwrap(), &policy());
        assert_eq!(
            host.policy_campaign(ORIGINAL_CAMPAIGN)
                .unwrap()
                .observed_disposition(),
            CampaignDisposition::Promoted,
        );
        assert!(host.policy_campaign(CAMPAIGN).is_err());
        drop(host);
        quiescent(&root);
    }
}
