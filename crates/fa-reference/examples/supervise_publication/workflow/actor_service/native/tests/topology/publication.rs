//! Complete publication selection reaches the original single native service.
//! Baseline joint policy does not fabricate a credibility activation.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::stream::generated::checked::source::GeneratedSourcePublication;

#[test]
fn single_native_topology_keeps_full_feed_snapshot_and_joint_baseline_contracts() {
    for joint in [false, true] {
        for fallback in [false, true] {
            let root = Root::new();
            let config = configured_at(&root, 0);
            let native = inputs(&root, &config);
            let (_, producer) =
                checked_tests::publication_at(&root, &config, fallback, ElapsedTick(1000));
            let document = checked_tests::profile_json(&root, &config, fallback);
            let document = if joint {
                format!(
                    r#"{{"schema":"fa.supervised-joint-publication/1","joint":{{"id":9,"generation":1,"minimum_safe_roots":2,"minimum_violation_roots":2,"maximum_escape_ppm":0,"maximum_false_stop_ppm":0,"max_cases":8,"max_member_outcomes":32}},"publication":{document}}}"#
                )
            } else {
                document
            };
            let publication = PublicationProfile::decode(document.as_bytes()).unwrap();
            let selected_contract =
                bootstrap::selection(&config, &native, Some(&publication)).unwrap();
            let policy = match selected_contract.publication {
                GeneratedSourcePublication::Joint {
                    publication,
                    policy,
                } => {
                    assert!(joint);
                    assert_eq!(publication.feed.unwrap().snapshot_fallback, fallback);
                    Some(policy)
                }
                GeneratedSourcePublication::Checked(publication) => {
                    assert!(!joint);
                    assert_eq!(publication.feed.unwrap().snapshot_fallback, fallback);
                    None
                }
                GeneratedSourcePublication::Stream { .. } => panic!("publication guard was lost"),
            };
            let store = config.store.clone();
            let profile = config.profile.clone();
            let decoder = native.decoder.clone();
            let tokenizer = native.tokenizer.clone();
            let retained = history(&config, &root, None, 1);
            let selected = mediated::Selection::read(
                &config,
                &creation(&root),
                false,
                Some(&retained),
                Some(&publication),
            )
            .unwrap();
            let (result, response, packet, reference) = run_with_publication(
                &root,
                config,
                native,
                91,
                &retained,
                &selected,
                Some(&publication),
                finish::Intent::Existing,
                ReviewDecision::Approve,
                || ElapsedTick(1000),
            );
            assert!(
                result.is_ok(),
                "joint={joint}, fallback={fallback}: {result:?}"
            );
            assert!(executed(&response));
            assert_eq!(
                ReleaseFrame::decode(&packet.action().spec().payload)
                    .unwrap()
                    .message(),
                Some("A")
            );
            assert_eq!(std::str::from_utf8(&reference).unwrap().lines().count(), 1);
            let source = checkpoint(&root, 1);
            assert_eq!(source.work().checks, 2);
            assert!(source.available());
            let generated = FileOversight::read_decoder_text_progress(
                &store, &profile, &decoder, &tokenizer, 7,
            )
            .unwrap();
            assert_eq!(generated.numerical.numerical.sampled_draws, 2);
            assert_eq!(generated.publication.executions, 1);
            assert_eq!(
                generated.publication.control.ledger.charged,
                packet.action().spec().units
            );
            if let Some(policy) = policy {
                assert!(
                    FileOversight::read_held_out_joint(&store, &profile, policy)
                        .unwrap()
                        .promotions
                        .is_empty()
                );
            }
            drop(producer);
        }
    }
}

#[test]
fn full_native_publication_cannot_replace_paired_source_or_history_archives() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let retained = history(&config, &root, None, 1);
    let source = creation(&root);
    let original = checked_tests::profile_json(&root, &config, true);
    let producer = root.0.join("producer/delivery.bin");
    for collision in [root.0.join("source-1.bin"), root.0.join("history-1.bin")] {
        let document = original.replace(producer.to_str().unwrap(), collision.to_str().unwrap());
        assert_ne!(document, original);
        let publication = PublicationProfile::decode(document.as_bytes()).unwrap();
        assert!(mediated::Selection::read(
            &config, &source, false, Some(&retained), Some(&publication),
        ).is_err());
        assert!(!config.store.exists());
        assert!(!collision.exists());
    }
}
