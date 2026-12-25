//! Original native Unknown receipts, exact source custody and storage barriers.
use super::*;
use crate::action::consequence::delivery::persistent::observed::driver::topology::FileDriverTopology;
use std::cell::Cell;

const GRAPH: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));
const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn seed(
    root: &Directory,
    p: FileOversightProfile,
    publish: bool,
) -> (FileOversight, TopologyCheckpoint, TopologyCheckpoint) {
    let (mut host, roles) = FileOversight::create_mediated_generated_text_stream_from_source(
        root.store(),
        p,
        fixtures::stopped_config(),
        tokenizer(false),
        selected(false),
        graph(1),
    )
    .unwrap();
    let captured = host
        .refresh_file_source(host.revision(), &mut source(root), ElapsedTick(1))
        .unwrap();
    let graph_path = root.store().with_file_name("graph.json");
    let inventory_path = root.store().with_file_name("inventory.json");
    fs::write(&graph_path, GRAPH).unwrap();
    fs::write(&inventory_path, INVENTORY).unwrap();
    let mut bound = roles
        .topology_observer
        .bind_topology_source(
            &host,
            host.revision(),
            graph_path.clone(),
            inventory_path.clone(),
            LoadedAuthorityTopology::from_json_bytes(GRAPH, INVENTORY).unwrap(),
        )
        .unwrap();
    let revision = host.revision();
    assert!(matches!(
        bound.refresh(&mut host, revision, 1).unwrap().checked,
        Some(Ok(CutCheck::Verified(_)))
    ));
    let custodian = FileDriverTopology::new(bound);
    let earlier = custodian.checkpoint(&host, GRAPH, INVENTORY).unwrap();
    let intent = command(&host, 7, request(b"ab", 2));
    host.generate_decoder_text(host.revision(), intent).unwrap();
    let attempt = submit(&mut host, captured.snapshot().clone());
    let keys = review(&mut host, &roles.oversight.human, &captured, attempt);
    host.dispatch(
        host.revision(),
        &keys.automatic,
        &keys.human,
        &keys.action,
        &keys.inputs,
        captured.snapshot().clone(),
    )
    .unwrap();
    assert_eq!(
        host.reconcile(host.revision(), attempt).unwrap(),
        Reconciliation::AwaitingResolution
    );
    if publish {
        // The original endpoint records a real outcome, but no broker receipt
        // acceptance follows it. Recovery must settle this charged Unknown.
        let actual = host
            .publish_checked(
                host.revision(),
                attempt,
                Some(&keys.inputs),
                captured.snapshot().clone(),
                ElapsedTick(1),
            )
            .unwrap();
        assert!(matches!(actual.outcome, EndpointOutcome::Executed { .. }));
    }
    assert_eq!(
        host.inspect().control.ledger.stages[&attempt],
        ActionState::Unknown
    );
    assert!(host.inspect().control.ledger.charged > 0);
    let saved = custodian.checkpoint(&host, GRAPH, INVENTORY).unwrap();
    assert_eq!(saved.work().checks, 1);
    fs::remove_file(graph_path).unwrap();
    fs::remove_file(inventory_path).unwrap();
    fs::remove_file(root.store().with_file_name("source.json")).unwrap();
    (host, saved, earlier)
}

fn open(
    root: &Directory,
    p: &FileOversightProfile,
    requirements: &FileMediatedRequirements,
    saved: &TopologyCheckpoint,
) -> FileMediatedGeneratedSourceRecovery {
    FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
        root.store(),
        p.clone(),
        requirements,
        &fixtures::stopped_config(),
        &tokenizer(false),
        selected(false),
        saved.history_anchor(),
    )
    .unwrap()
}

fn ready_receipt(run: &mut FileGeneratedReceiptTopologyRecovery) {
    while run.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
        let before = run.progress();
        let after = run.advance(before.replayed_events, 1).unwrap();
        assert_eq!(after.replayed_events, before.replayed_events + 1);
        assert_eq!(after.attempted_events, after.replayed_events);
    }
    assert_eq!(
        run.progress().status,
        FileGeneratedSourceRecoveryStatus::Ready
    );
    run.check_request().unwrap();
}

#[test]
fn native_receipt_settlement_and_missing_receipt_preserve_numerical_work_and_source_custody() {
    for published in [false, true] {
        let root = Directory::new();
        let (host, saved, _) = seed(&root, profile(), published);
        let requirements = expected(&host, false);
        let before = host.inspect();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let original_text = host.decoder_text_progress(7).unwrap();
        drop(host);
        let mut run = open(&root, &profile(), &requirements, &saved);
        advance(&mut run);
        let clock_calls = Cell::new(0);
        let result = run
            .finish_reconciled_receipt_with_checkpoint(
                91,
                7,
                &request(b"ab", 2),
                None,
                &saved,
                || {
                    clock_calls.set(clock_calls.get() + 1);
                    ElapsedTick(2)
                },
            )
            .unwrap();
        assert_eq!(clock_calls.get(), 1);
        let after = result.snapshot();
        assert_eq!(after.revision, before.revision + 3);
        assert_eq!(
            after.control.ledger.stages[&1],
            if published {
                ActionState::Confirmed
            } else {
                ActionState::Unknown
            }
        );
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(after.executions, u64::from(published));
        assert_eq!(after.executions, before.executions);
        assert_eq!(after.payload, before.payload);
        assert_eq!(result.reconciled_from(), before.revision);
        let paired = result.topology_checkpoint();
        assert_eq!(paired.history_anchor(), result.history_anchor());
        assert_eq!(paired.work(), saved.work());
        assert_eq!(paired.last_operation(), saved.last_operation());
        assert_eq!(paired.topology_bytes(), saved.topology_bytes());
        assert_eq!(paired.inventory_bytes(), saved.inventory_bytes());
        assert!(!paired.available());
        let read = FileOversight::read_decoder_text_progress(
            root.store(),
            &profile(),
            &fixtures::stopped_config(),
            &tokenizer(false),
            7,
        )
        .unwrap();
        assert_eq!(read.numerical.numerical, numerical);
        assert_eq!(
            read.text.generation_revision(),
            original_text.generation_revision()
        );
        assert_eq!(read.publication, *after);

        // The prior independently retained pair can repair failed archive
        // export without spending another event, clock or effect.
        let canonical = fs::read(root.store().join(storage::CANONICAL)).unwrap();
        let mut retry = open(&root, &profile(), &requirements, &saved)
            .require_receipt_checkpoint(&saved, 91, 7, &request(b"ab", 2), None)
            .unwrap();
        ready_receipt(&mut retry);
        assert_eq!(
            retry
                .finish_reconciled_receipt_with_history(|| panic!(
                    "exact receipt confirmation must not sample time"
                ),)
                .unwrap(),
            result
        );
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            canonical
        );
        for name in ["graph.json", "inventory.json", "source.json"] {
            assert!(!root.store().with_file_name(name).exists());
        }
    }
}

#[test]
fn native_receipt_selection_and_exact_source_cut_refuse_before_clock_or_cleanup() {
    let root = Directory::new();
    let (host, saved, earlier) = seed(&root, profile(), true);
    let requirements = expected(&host, false);
    let original = bytes(&host);
    drop(host);
    let staging = root.store().join("delivery.pending");
    fs::write(&staging, b"preserve refused receipt staging").unwrap();
    for invalid in 0..5 {
        let mut run = open(&root, &profile(), &requirements, &saved);
        if invalid != 4 {
            advance(&mut run);
        }
        let recipe = request(if invalid == 1 { b"ba" } else { b"ab" }, 2);
        let result = run.finish_reconciled_receipt_with_checkpoint(
            if invalid == 0 { 92 } else { 91 },
            7,
            &recipe,
            (invalid == 2).then_some(90),
            if invalid == 3 { &earlier } else { &saved },
            || panic!("invalid selection cannot sample the clock"),
        );
        assert!(result.is_err());
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
        assert_eq!(
            fs::read(&staging).unwrap(),
            b"preserve refused receipt staging"
        );
    }
}

#[test]
fn native_receipt_replacement_barriers_return_no_candidate_and_exact_visible_suffix_is_repairable()
{
    for barrier in [JournalIo::Stage, JournalIo::DirectorySync] {
        let root = Directory::new();
        let (host, saved, _) = seed(&root, profile(), true);
        let requirements = expected(&host, false);
        let before = host.inspect();
        let original = bytes(&host);
        drop(host);
        let mut run = open(&root, &profile(), &requirements, &saved);
        advance(&mut run);
        run.fail_storage_once(barrier);
        assert!(matches!(run.finish_reconciled_receipt_with_checkpoint(
            91, 7, &request(b"ab", 2), None, &saved, || ElapsedTick(2),
        ), Err(JournalError::Io(error)) if error.operation == barrier));
        let failed_image = fs::read(root.store().join(storage::CANONICAL)).unwrap();
        if barrier == JournalIo::Stage {
            assert_eq!(failed_image, original);
        } else {
            assert_ne!(failed_image, original);
        }
        let mut repair = open(&root, &profile(), &requirements, &saved)
            .require_receipt_checkpoint(&saved, 91, 7, &request(b"ab", 2), None)
            .unwrap();
        ready_receipt(&mut repair);
        let calls = Cell::new(0);
        let result = repair
            .finish_reconciled_receipt_with_history(|| {
                calls.set(calls.get() + 1);
                assert_eq!(
                    barrier,
                    JournalIo::Stage,
                    "visible suffix may not repeat the transaction"
                );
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
                failed_image
            );
        }
        assert_eq!(
            result.topology_checkpoint().history_anchor(),
            result.history_anchor()
        );
    }
}

#[test]
fn native_receipt_canonical_substitution_and_ordinary_capacity_cannot_spend_terminal_reserve() {
    let root = Directory::new();
    let (host, saved, _) = seed(&root, profile(), true);
    let requirements = expected(&host, false);
    let count = host.revision() as usize;
    let original = bytes(&host);
    drop(host);
    let mut run = open(&root, &profile(), &requirements, &saved);
    advance(&mut run);
    let staging = root.store().join("delivery.pending");
    fs::write(&staging, b"do not clean substituted history").unwrap();
    let mut substituted = original;
    substituted.push(0);
    fs::write(root.store().join(storage::CANONICAL), &substituted).unwrap();
    assert!(
        run.finish_reconciled_receipt_with_checkpoint(
            91,
            7,
            &request(b"ab", 2),
            None,
            &saved,
            || panic!("changed canonical bytes must refuse before clock"),
        )
        .is_err()
    );
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        substituted
    );
    assert_eq!(
        fs::read(staging).unwrap(),
        b"do not clean substituted history"
    );

    let limited = Directory::new();
    let mut p = profile();
    p.delivery.limits.events = count + RecoveryReserve::terminal().events + 2;
    let (host, saved, _) = seed(&limited, p.clone(), true);
    assert_eq!(host.revision() as usize, count);
    assert_eq!(
        host.journal_capacity().unwrap().ordinary_remaining().events,
        2
    );
    let requirements = expected(&host, false);
    let original = bytes(&host);
    drop(host);
    let staging = limited.store().join("delivery.pending");
    fs::write(&staging, b"retain ordinary-capacity failure").unwrap();
    let mut run = open(&limited, &p, &requirements, &saved);
    advance(&mut run);
    assert!(matches!(
        run.finish_reconciled_receipt_with_checkpoint(
            91,
            7,
            &request(b"ab", 2),
            None,
            &saved,
            || ElapsedTick(2),
        ),
        Err(JournalError::Contract(Error::Limit))
    ));
    assert_eq!(
        fs::read(limited.store().join(storage::CANONICAL)).unwrap(),
        original
    );
    assert_eq!(
        fs::read(staging).unwrap(),
        b"retain ordinary-capacity failure"
    );
}

#[test]
fn native_receipt_repair_cannot_absorb_unrelated_later_work_or_weaken_selected_floors() {
    let root = Directory::new();
    let (host, saved, _) = seed(&root, profile(), true);
    let requirements = expected(&host, false);
    drop(host);
    let mut run = open(&root, &profile(), &requirements, &saved);
    advance(&mut run);
    let result = run
        .finish_reconciled_receipt_with_checkpoint(91, 7, &request(b"ab", 2), None, &saved, || {
            ElapsedTick(2)
        })
        .unwrap();
    let canonical = fs::read(root.store().join(storage::CANONICAL)).unwrap();
    let staging = root.store().join("delivery.pending");
    fs::write(&staging, b"preserve stronger floor refusal").unwrap();
    let mut stronger = requirements.clone();
    stronger.oversight.minimum.authority_epoch = u64::MAX;
    let mut refused = open(&root, &profile(), &stronger, &saved)
        .require_receipt_checkpoint(&saved, 91, 7, &request(b"ab", 2), None)
        .unwrap();
    while refused.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
        if refused
            .advance(refused.progress().replayed_events, 1)
            .is_err()
        {
            break;
        }
    }
    assert!(matches!(
        refused.progress().status,
        FileGeneratedSourceRecoveryStatus::Failed(_)
    ));
    assert!(
        refused
            .finish_reconciled_receipt_with_history(|| panic!(
                "stronger floor must remain enforced"
            ),)
            .is_err()
    );
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(&staging).unwrap(),
        b"preserve stronger floor refusal"
    );

    let mut current = requirements.clone();
    current.topology.available = false;
    let mut later = open(&root, &profile(), &current, result.topology_checkpoint());
    advance(&mut later);
    let (host, _) = later.finish().unwrap();
    let advanced = bytes(&host);
    drop(host);
    fs::write(&staging, b"preserve unrelated suffix").unwrap();
    assert!(
        open(&root, &profile(), &requirements, &saved)
            .require_receipt_checkpoint(&saved, 91, 7, &request(b"ab", 2), None)
            .is_err()
    );
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        advanced
    );
    assert_eq!(fs::read(staging).unwrap(), b"preserve unrelated suffix");
}
