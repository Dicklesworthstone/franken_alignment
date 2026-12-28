//! The same native Message/review/Unknown fixture under the two unmediated
//! guard contracts. No source checkpoint or live mediator may stand in for either.
use super::*;
use crate::action::consequence::delivery::persistent::{
    abandonment::FileAbandonRequest,
    observed::{
        credibility::andon::tests as accounting,
        guarded::{
            evaluation::andon::FileAndonRecoveryRequirements, recovery::FileAbandonedHistory,
        },
    },
};

#[test]
fn native_guarded_abandonment_binds_the_original_anchor_and_confirms_only_its_exact_retry() {
    for evaluated in [false, true] {
        let root = Directory::new();
        let selection = selected(false);
        let (mut host, human) = if evaluated {
            let contracts = FileGeneratedEvaluationConfig::new(accounting::protocol())
                .with_andon(accounting::config())
                .unwrap();
            let (host, roles) = FileOversight::create_generated_text_stream_from_source_evaluated(
                root.store(),
                profile(),
                fixtures::stopped_config(),
                tokenizer(false),
                selection,
                contracts,
            )
            .unwrap();
            (host, roles.oversight.human)
        } else {
            FileOversight::create_generated_text_stream_from_source(
                root.store(),
                profile(),
                fixtures::stopped_config(),
                tokenizer(false),
                selection,
            )
            .unwrap()
        };
        let captured = host
            .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
            .unwrap();
        let intent = command(&host, 7, request(b"ab", 2));
        host.generate_decoder_text(host.revision(), intent).unwrap();
        let attempt = submit(&mut host, captured.snapshot().clone());
        let keys = review(&mut host, &human, &captured, attempt);
        host.dispatch(
            host.revision(),
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            captured.snapshot().clone(),
        )
        .unwrap();
        let dispatch_anchor = host.history_anchor().unwrap();
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::AwaitingResolution
        );
        let original = host.history_anchor().unwrap();
        let before = host.inspect();
        let request = FileAbandonRequest {
            attempt,
            operation: 734,
            expected_control_sequence: before.control.sequence,
            expected_authority_epoch: before.control.ledger.epoch,
        };
        let expected = FileRecoveryRequirements {
            guards: FileGuardSet {
                stream: Some(StreamProfile::new(9, 1, 4, 64, 256).unwrap()),
                decoder: Some(fixtures::stopped_config()),
                decoder_stop: None,
                source: Some(selected(false).source),
                identity: None,
                campaigns: None,
                credential: None,
                judges: Default::default(),
            },
            effective_policy: profile().delivery.policy,
            credential_epoch: None,
            minimum: FileRecoveryFloor {
                journal_revision: before.revision,
                control_sequence: before.control.sequence,
                authority_epoch: before.control.ledger.epoch,
            },
        };
        let andon = evaluated.then(|| {
            FileAndonRecoveryRequirements::new(
                expected.clone(),
                accounting::config(),
                host.andon_ledger()
                    .unwrap()
                    .windows()
                    .values()
                    .map(|window| window.budget)
                    .collect(),
                host.andon_source().unwrap().revision(),
            )
            .unwrap()
        });
        drop(host);
        let finish = |request,
                      anchor: &FileHistoryAnchor,
                      accounted: bool|
         -> Result<FileAbandonedHistory, JournalError> {
            if accounted {
                let mut cursor = FileOversight::begin_open_andon_guarded_generated_text_stream_from_source_anchored(
                    root.store(), profile(), andon.as_ref().unwrap(), &fixtures::stopped_config(),
                    &tokenizer(false), selected(false), &accounting::protocol(), anchor,
                )?;
                while cursor.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
                    cursor.advance(cursor.progress().replayed_events, 1)?;
                }
                cursor.finish_abandoned_with_anchor(request)
            } else {
                let mut cursor =
                    FileOversight::begin_open_guarded_generated_text_stream_from_source_anchored(
                        root.store(),
                        profile(),
                        &expected,
                        &fixtures::stopped_config(),
                        &tokenizer(false),
                        selected(false),
                        anchor,
                    )?;
                while cursor.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
                    cursor.advance(cursor.progress().replayed_events, 1)?;
                }
                cursor.finish_abandoned_with_anchor(request)
            }
        };
        let canonical = root.store().join(storage::CANONICAL);
        let pending = root.store().join("delivery.pending");
        let previous = fs::read(&canonical).unwrap();
        fs::write(&pending, b"preserve staged bytes on refusal").unwrap();
        assert!(finish(request, &dispatch_anchor, evaluated).is_err());
        assert!(
            finish(
                FileAbandonRequest {
                    expected_authority_epoch: u64::MAX,
                    ..request
                },
                &original,
                evaluated
            )
            .is_err()
        );
        if evaluated {
            assert!(finish(request, &original, false).is_err());
        }
        assert_eq!(fs::read(&canonical).unwrap(), previous);
        assert_eq!(
            fs::read(pending).unwrap(),
            b"preserve staged bytes on refusal"
        );
        let disposition = finish(request, &original, evaluated).unwrap();
        let after = disposition.snapshot();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(
            after.control.ledger.stages[&attempt],
            ActionState::IrrecoverablyUnknown
        );
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(after.executions, before.executions);
        assert_eq!(after.payload, before.payload);
        let acknowledged = fs::read(&canonical).unwrap();
        assert_eq!(finish(request, &original, evaluated).unwrap(), disposition);
        assert_eq!(
            finish(request, disposition.history_anchor(), evaluated).unwrap(),
            disposition
        );
        assert!(
            finish(
                FileAbandonRequest {
                    operation: 735,
                    ..request
                },
                &original,
                evaluated
            )
            .is_err()
        );
        assert_eq!(fs::read(canonical).unwrap(), acknowledged);
    }
}
