//! The same real native Message/review/Unknown under exact plain and Andon guards.
//! These fixtures establish composition and custody, not deployed model quality.
use super::*;
use crate::action::consequence::activation::monitor::decoder::sampled::generation::text::TextGenerationRequest;
use crate::action::consequence::delivery::persistent::observed::{
    credibility::andon::tests as accounting,
    guarded::{
        evaluation::andon::{
            FileAndonRecoveryRequirements, generated::FileAndonGeneratedSourceRecovery,
        },
        generated_recovery::FileGuardedGeneratedSourceRecovery,
    },
    stream::generated::checked::source::{
        FileReconciledGeneratedHistory, evaluation::FileGeneratedEvaluationConfig,
    },
};
use crate::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use std::cell::Cell;

struct Requirements {
    base: FileRecoveryRequirements,
    andon: Option<FileAndonRecoveryRequirements>,
}

enum Cursor {
    Plain(FileGuardedGeneratedSourceRecovery),
    Accounted(FileAndonGeneratedSourceRecovery),
}

impl Cursor {
    fn ready(&mut self) -> Result<(), JournalError> {
        loop {
            let current = match self {
                Self::Plain(run) => run.progress(),
                Self::Accounted(run) => run.progress(),
            };
            if current.status == FileGeneratedSourceRecoveryStatus::Ready {
                return Ok(());
            }
            assert_eq!(current.status, FileGeneratedSourceRecoveryStatus::Replaying);
            let after = match self {
                Self::Plain(run) => run.advance(current.replayed_events, 1)?,
                Self::Accounted(run) => run.advance(current.replayed_events, 1)?,
            };
            assert_eq!(after.replayed_events, current.replayed_events + 1);
            assert_eq!(after.attempted_events, after.replayed_events);
        }
    }

    fn finish<F>(
        self,
        repair: bool,
        request_id: u64,
        raw: &TextGenerationRequest,
        after: Option<u64>,
        clock: F,
    ) -> Result<FileReconciledGeneratedHistory, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        match (self, repair) {
            (Self::Plain(run), false) => {
                run.finish_reconciled_receipt_with_anchor(request_id, 7, raw, after, clock)
            }
            (Self::Accounted(run), false) => {
                run.finish_reconciled_receipt_with_anchor(request_id, 7, raw, after, clock)
            }
            (Self::Plain(run), true) => {
                run.finish_reconciled_receipt_checkpoint(request_id, 7, raw, after, clock)
            }
            (Self::Accounted(run), true) => {
                run.finish_reconciled_receipt_checkpoint(request_id, 7, raw, after, clock)
            }
        }
    }
}

fn seed(
    root: &Directory,
    p: FileOversightProfile,
    evaluated: bool,
    published: bool,
) -> (
    FileOversight,
    Requirements,
    FileHistoryAnchor,
    FileHistoryAnchor,
) {
    let selection = selected(false);
    let (mut host, human) = if evaluated {
        let contracts = FileGeneratedEvaluationConfig::new(accounting::protocol())
            .with_andon(accounting::config())
            .unwrap();
        let (host, roles) = FileOversight::create_generated_text_stream_from_source_evaluated(
            root.store(),
            p.clone(),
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
            p.clone(),
            fixtures::stopped_config(),
            tokenizer(false),
            selection,
        )
        .unwrap()
    };
    let captured = host
        .refresh_file_source(host.revision(), &mut source(root), ElapsedTick(1))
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
    let earlier = host.history_anchor().unwrap();
    assert_eq!(
        host.reconcile(host.revision(), attempt).unwrap(),
        Reconciliation::AwaitingResolution
    );
    if published {
        assert!(matches!(
            host.publish_checked(
                host.revision(),
                attempt,
                Some(&keys.inputs),
                captured.snapshot().clone(),
                ElapsedTick(1)
            )
            .unwrap()
            .outcome,
            EndpointOutcome::Executed { .. }
        ));
    }
    let before = host.inspect();
    assert_eq!(before.control.ledger.stages[&attempt], ActionState::Unknown);
    assert!(before.control.ledger.charged > 0);
    let base = FileRecoveryRequirements {
        guards: FileGuardSet {
            stream: Some(StreamProfile::new(9, 1, 4, 64, 256).unwrap()),
            decoder: Some(fixtures::stopped_config()),
            decoder_stop: None,
            source: Some(selection.source),
            identity: None,
            campaigns: None,
            credential: None,
            judges: Default::default(),
        },
        effective_policy: p.delivery.policy,
        credential_epoch: None,
        minimum: FileRecoveryFloor {
            journal_revision: before.revision,
            control_sequence: before.control.sequence,
            authority_epoch: before.control.ledger.epoch,
        },
    };
    let andon = evaluated.then(|| {
        FileAndonRecoveryRequirements::new(
            base.clone(),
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
    let anchor = host.history_anchor().unwrap();
    fs::remove_file(root.store().with_file_name("source.json")).unwrap();
    (host, Requirements { base, andon }, anchor, earlier)
}

fn open(
    root: &Directory,
    p: &FileOversightProfile,
    expected: &Requirements,
    anchor: &FileHistoryAnchor,
) -> Result<Cursor, JournalError> {
    match &expected.andon {
        Some(andon) => {
            FileOversight::begin_open_andon_guarded_generated_text_stream_from_source_anchored(
                root.store(),
                p.clone(),
                andon,
                &fixtures::stopped_config(),
                &tokenizer(false),
                selected(false),
                &accounting::protocol(),
                anchor,
            )
            .map(Cursor::Accounted)
        }
        None => FileOversight::begin_open_guarded_generated_text_stream_from_source_anchored(
            root.store(),
            p.clone(),
            &expected.base,
            &fixtures::stopped_config(),
            &tokenizer(false),
            selected(false),
            anchor,
        )
        .map(Cursor::Plain),
    }
}

#[test]
fn unmediated_native_receipts_settle_execution_and_keep_missing_liabilities_without_live_sources() {
    for evaluated in [false, true] {
        for published in [false, true] {
            let root = Directory::new();
            let (host, expected, anchor, _) = seed(&root, profile(), evaluated, published);
            let before = host.inspect();
            let numerical = host.decoder_inspection().unwrap().numerical;
            let text = host.decoder_text_progress(7).unwrap();
            drop(host);
            let mut run = open(&root, &profile(), &expected, &anchor).unwrap();
            run.ready().unwrap();
            let calls = Cell::new(0);
            let result = run
                .finish(false, 91, &request(b"ab", 2), None, || {
                    calls.set(calls.get() + 1);
                    ElapsedTick(2)
                })
                .unwrap();
            assert_eq!(calls.get(), 1);
            let after = result.snapshot();
            assert_eq!(after.revision, before.revision + 3);
            assert_eq!(result.reconciled_from(), anchor.revision());
            assert_eq!(result.history_anchor().revision(), after.revision);
            assert_eq!(
                after.control.ledger.stages[&1],
                if published {
                    ActionState::Confirmed
                } else {
                    ActionState::Unknown
                }
            );
            assert_eq!(
                matches!(
                    result.outcome(),
                    Knowledge::Known {
                        value: ActorOutcome::Executed,
                        ..
                    }
                ),
                published
            );
            assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
            assert_eq!(after.executions, before.executions);
            assert_eq!(after.executions, u64::from(published));
            assert_eq!(after.payload, before.payload);
            let read = FileOversight::read_decoder_text_progress(
                root.store(),
                &profile(),
                &fixtures::stopped_config(),
                &tokenizer(false),
                7,
            )
            .unwrap();
            assert_eq!(read.numerical.numerical, numerical);
            assert_eq!(read.text.generation_revision(), text.generation_revision());
            assert_eq!(read.publication, *after);
            let canonical = fs::read(root.store().join(storage::CANONICAL)).unwrap();
            let mut retry = open(&root, &profile(), &expected, &anchor).unwrap();
            retry.ready().unwrap();
            assert_eq!(
                retry
                    .finish(true, 91, &request(b"ab", 2), None, || panic!(
                        "confirmed receipt custody cannot read time"
                    ))
                    .unwrap(),
                result
            );
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                canonical
            );
            assert!(!root.store().with_file_name("source.json").exists());
        }
    }
}

#[test]
fn original_expiry_seal_refunds_only_proven_nonexecution_and_retention_loss_stays_charged() {
    for evaluated in [false, true] {
        for (published, now, resolved) in [
            (false, 101, true),
            (false, 10_000, false),
            (true, 10_000, false),
        ] {
            let root = Directory::new();
            let (host, expected, anchor, _) = seed(&root, profile(), evaluated, published);
            let before = host.inspect();
            drop(host);
            let mut run = open(&root, &profile(), &expected, &anchor).unwrap();
            run.ready().unwrap();
            let result = run
                .finish(false, 91, &request(b"ab", 2), None, || ElapsedTick(now))
                .unwrap();
            let after = result.snapshot();
            assert_eq!(after.executions, before.executions);
            assert_eq!(after.payload, before.payload);
            assert_eq!(
                after.control.ledger.stages[&1],
                if resolved {
                    ActionState::ConfirmedNotExecuted
                } else {
                    ActionState::Unknown
                }
            );
            assert_eq!(
                after.control.ledger.charged,
                if resolved {
                    0
                } else {
                    before.control.ledger.charged
                }
            );
            assert_eq!(
                matches!(
                    result.outcome(),
                    Knowledge::Known {
                        value: ActorOutcome::ConfirmedNotExecuted,
                        ..
                    }
                ),
                resolved
            );
        }
    }
}

#[test]
fn unmediated_receipt_selection_refuses_before_clock_or_cleanup_and_never_drops_accounting() {
    for evaluated in [false, true] {
        let root = Directory::new();
        let (host, expected, anchor, earlier) = seed(&root, profile(), evaluated, true);
        let original = bytes(&host);
        drop(host);
        let pending = root.store().join("delivery.pending");
        fs::write(&pending, b"retain refused staging").unwrap();
        for invalid in 0..5 {
            let mut run = open(
                &root,
                &profile(),
                &expected,
                if invalid == 3 { &earlier } else { &anchor },
            )
            .unwrap();
            if invalid != 4 {
                run.ready().unwrap();
            }
            assert!(
                run.finish(
                    false,
                    if invalid == 0 { 92 } else { 91 },
                    &request(if invalid == 1 { b"ba" } else { b"ab" }, 2),
                    (invalid == 2).then_some(90),
                    || panic!("invalid receipt selection read time")
                )
                .is_err()
            );
        }
        if evaluated {
            let mut downgraded = open(
                &root,
                &profile(),
                &Requirements {
                    base: expected.base.clone(),
                    andon: None,
                },
                &anchor,
            )
            .unwrap();
            assert!(downgraded.ready().is_err());
            assert!(
                downgraded
                    .finish(false, 91, &request(b"ab", 2), None, || panic!(
                        "omitted accounting read time"
                    ))
                    .is_err()
            );
            // A separately selected accounting protocol cannot replace the
            // original protocol even with identical native and history inputs.
            let mut protocol = accounting::protocol();
            protocol.domain += 1;
            assert!(
                FileOversight::begin_open_andon_guarded_generated_text_stream_from_source_anchored(
                    root.store(),
                    profile(),
                    expected.andon.as_ref().unwrap(),
                    &fixtures::stopped_config(),
                    &tokenizer(false),
                    selected(false),
                    &protocol,
                    &anchor,
                )
                .is_err()
            );
        }
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
        assert_eq!(fs::read(pending).unwrap(), b"retain refused staging");
    }
}

#[test]
fn plain_receipt_cannot_reinterpret_topology_or_accept_changed_policy_and_stronger_floors() {
    let root = Directory::new();
    let (host, _) = create(&root, false);
    let expected = expected(&host, false).oversight;
    let anchor = host.history_anchor().unwrap();
    let original = bytes(&host);
    drop(host);
    assert!(
        FileOversight::begin_open_guarded_generated_text_stream_from_source_anchored(
            root.store(),
            profile(),
            &expected,
            &fixtures::stopped_config(),
            &tokenizer(false),
            selected(false),
            &anchor,
        )
        .is_err()
    );
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        original
    );

    for evaluated in [false, true] {
        let root = Directory::new();
        let (host, expected, anchor, _) = seed(&root, profile(), evaluated, true);
        let original = bytes(&host);
        drop(host);
        for altered in 0..4 {
            let mut changed = expected.base.clone();
            match altered {
                0 => {
                    changed.effective_policy =
                        Policy::new(2, vec![Predicate::PayloadAtMost(4096)]).unwrap()
                }
                1 => changed.minimum.authority_epoch = u64::MAX,
                2 => changed.minimum.control_sequence = u64::MAX,
                _ => changed.minimum.journal_revision = u64::MAX,
            }
            let andon = evaluated.then(|| {
                FileAndonRecoveryRequirements::new(
                    changed.clone(),
                    accounting::config(),
                    vec![accounting::budget()],
                    0,
                )
                .unwrap()
            });
            let mut run = open(
                &root,
                &profile(),
                &Requirements {
                    base: changed,
                    andon,
                },
                &anchor,
            )
            .unwrap();
            assert!(run.ready().is_err());
            assert!(
                run.finish(true, 91, &request(b"ab", 2), None, || panic!(
                    "changed independent requirements read time"
                ))
                .is_err()
            );
        }
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
    }
}

#[test]
fn plain_receipt_exact_repair_handles_original_replacement_barriers_without_repeated_effects() {
    for barrier in [JournalIo::Stage, JournalIo::DirectorySync] {
        let root = Directory::new();
        let (host, expected, anchor, _) = seed(&root, profile(), false, true);
        let before = host.inspect();
        let original = bytes(&host);
        drop(host);
        let mut run = open(&root, &profile(), &expected, &anchor).unwrap();
        run.ready().unwrap();
        let Cursor::Plain(ref plain) = run else {
            unreachable!()
        };
        plain.fail_storage_once(barrier);
        assert!(
            matches!(run.finish(false, 91, &request(b"ab", 2), None, || ElapsedTick(2)),
            Err(JournalError::Io(error)) if error.operation == barrier)
        );
        let failed = fs::read(root.store().join(storage::CANONICAL)).unwrap();
        assert_eq!(failed == original, barrier == JournalIo::Stage);
        let mut repair = open(&root, &profile(), &expected, &anchor).unwrap();
        repair.ready().unwrap();
        let calls = Cell::new(0);
        let result = repair
            .finish(true, 91, &request(b"ab", 2), None, || {
                calls.set(calls.get() + 1);
                assert_eq!(barrier, JournalIo::Stage);
                ElapsedTick(2)
            })
            .unwrap();
        assert_eq!(calls.get(), usize::from(barrier == JournalIo::Stage));
        assert_eq!(result.snapshot().revision, before.revision + 3);
        assert_eq!(
            result.snapshot().control.ledger.stages[&1],
            ActionState::Confirmed
        );
        assert_eq!(result.snapshot().executions, 1);
        assert_eq!(
            result.snapshot().control.ledger.charged,
            before.control.ledger.charged
        );
        if barrier == JournalIo::DirectorySync {
            assert_eq!(
                fs::read(root.store().join(storage::CANONICAL)).unwrap(),
                failed
            );
        }
        let mut ordinary = open(&root, &profile(), &expected, &anchor).unwrap();
        ordinary.ready().unwrap();
        assert!(
            ordinary
                .finish(false, 91, &request(b"ab", 2), None, || panic!(
                    "ordinary call cannot repair a stale input cut"
                ))
                .is_err()
        );
    }
}

#[test]
fn plain_receipt_rechecks_canonical_bytes_and_refuses_unrelated_history_after_the_anchor() {
    let root = Directory::new();
    let (host, expected, anchor, _) = seed(&root, profile(), false, true);
    let original = bytes(&host);
    drop(host);
    let mut run = open(&root, &profile(), &expected, &anchor).unwrap();
    run.ready().unwrap();
    let canonical = root.store().join(storage::CANONICAL);
    let pending = root.store().join("delivery.pending");
    fs::write(&pending, b"retain substituted staging").unwrap();
    let mut changed = original.clone();
    changed.push(0);
    fs::write(&canonical, &changed).unwrap();
    assert!(
        run.finish(false, 91, &request(b"ab", 2), None, || panic!(
            "changed canonical image read time"
        ))
        .is_err()
    );
    assert_eq!(fs::read(&canonical).unwrap(), changed);
    assert_eq!(fs::read(&pending).unwrap(), b"retain substituted staging");
    fs::write(&canonical, original).unwrap();
    let mut run = open(&root, &profile(), &expected, &anchor).unwrap();
    run.ready().unwrap();
    let Cursor::Plain(run) = run else {
        unreachable!()
    };
    let (host, _) = run.finish().unwrap(); // one Fence is not a receipt triplet
    let advanced = bytes(&host);
    drop(host);
    fs::write(&pending, b"retain unrelated suffix").unwrap();
    let mut run = open(&root, &profile(), &expected, &anchor).unwrap();
    run.ready().unwrap();
    assert!(
        run.finish(true, 91, &request(b"ab", 2), None, || panic!(
            "unrelated suffix read time"
        ))
        .is_err()
    );
    assert_eq!(fs::read(canonical).unwrap(), advanced);
    assert_eq!(fs::read(pending).unwrap(), b"retain unrelated suffix");
}

#[test]
fn native_receipt_cannot_consume_the_terminal_only_reserve() {
    let original = Directory::new();
    let (host, _, _, _) = seed(&original, profile(), false, true);
    let count = host.revision() as usize;
    drop(host);
    let root = Directory::new();
    let mut p = profile();
    p.delivery.limits.events = count + RecoveryReserve::terminal().events + 2;
    let (host, expected, anchor, _) = seed(&root, p.clone(), false, true);
    assert_eq!(
        host.journal_capacity().unwrap().ordinary_remaining().events,
        2
    );
    let original = bytes(&host);
    drop(host);
    let pending = root.store().join("delivery.pending");
    fs::write(&pending, b"retain ordinary-capacity refusal").unwrap();
    let mut run = open(&root, &p, &expected, &anchor).unwrap();
    run.ready().unwrap();
    assert!(matches!(
        run.finish(false, 91, &request(b"ab", 2), None, || ElapsedTick(2)),
        Err(JournalError::Contract(Error::Limit))
    ));
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        original
    );
    assert_eq!(
        fs::read(pending).unwrap(),
        b"retain ordinary-capacity refusal"
    );
}
