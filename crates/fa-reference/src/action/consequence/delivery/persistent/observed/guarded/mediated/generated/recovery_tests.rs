//! Anchored original replay, nonresurrection, terminal Stop and storage failures.
use super::*;
use crate::action::consequence::policy_campaign::ReplayLimits;

fn seed_pending(root: &Directory, checked: bool) -> (FileOversight, FileMediatedRoles) {
    let (mut host, roles) = create(root, checked);
    host.refresh_file_source(host.revision(), &mut source(root), ElapsedTick(1))
        .unwrap();
    certify(&mut host, &roles.topology_observer, graph(1));
    let intent = command(&host, 7, request(b"ab", 2));
    host.begin_decoder_text(host.revision(), intent).unwrap();
    host.advance_decoder_text(host.revision(), 7, 0).unwrap();
    (host, roles)
}

#[test]
fn native_pending_work_survives_one_fence_and_continues_with_fresh_source_and_newer_topology() {
    for checked in [false, true] {
        let root = Directory::new();
        let (host, old_roles) = seed_pending(&root, checked);
        let requirements = expected(&host, checked);
        let anchor = host.history_anchor().unwrap();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let source_identity = host.file_source_status().unwrap().producer;
        let progress = host.decoder_text_progress(7).unwrap();
        let before = host.revision();
        let original = bytes(&host);
        drop(host);
        let mut run = begin(&root, checked, &requirements, &anchor)
            .unwrap()
            .require_recovery_reserve(RecoveryReserve::terminal())
            .unwrap();
        assert_eq!(run.progress().attempted_events, 0);
        advance(&mut run);
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            original
        );
        assert!(run.recorded_message(91, 7, &request(b"ab", 2)).is_err());
        let (mut host, roles) = run.finish().unwrap();
        assert_eq!(host.revision(), before + 1);
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        assert!(host.decoder_inspection().unwrap().paused);
        assert_eq!(
            host.decoder_text_progress(7).unwrap().generation_revision(),
            progress.generation_revision()
        );
        assert_eq!(host.file_source_status().unwrap().producer, source_identity);
        assert!(!host.clock_ready());
        assert!(!host.mediation_snapshot().unwrap().available);
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert!(
            host.inspect().control.ledger.epoch > requirements.oversight.minimum.authority_epoch
        );
        assert!(
            host.advance_decoder_text(host.revision(), 7, progress.generation_revision())
                .is_err()
        );
        let proposal = graph(1).propose_cut(&[2]).unwrap();
        let revision = host.revision();
        let epoch = host.inspect().control.ledger.epoch;
        assert!(
            old_roles
                .topology_observer
                .certify(&mut host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS)
                .is_err()
        );
        // Fresh observer custody alone cannot recertify a withdrawn old graph.
        let revision = host.revision();
        assert!(!matches!(
            roles.topology_observer.certify(
                &mut host,
                revision,
                epoch,
                &proposal,
                MAX_CHECK_EDGE_VISITS
            ),
            Ok(Ok(CutCheck::Verified(_)))
        ));
        host.refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(2))
            .unwrap();
        let revision = host.revision();
        let update = FileMediationUpdate {
            operation: 11,
            expected_generation: 1,
            expected_authority_epoch: host.inspect().control.ledger.epoch,
            next: Some(graph(2)),
        };
        roles
            .topology_observer
            .update(&mut host, revision, &update)
            .unwrap();
        certify(&mut host, &roles.topology_observer, graph(2));
        host.resume_decoder(
            host.revision(),
            numerical.actor_revision,
            numerical.position,
        )
        .unwrap();
        while !host.decoder_text_progress(7).unwrap().is_complete() {
            let next = host.decoder_text_progress(7).unwrap().generation_revision();
            host.advance_decoder_text(host.revision(), 7, next).unwrap();
        }
        let complete = host.decoder_text_progress(7).unwrap();
        assert_eq!(complete.finish(), Some(Ok(GenerationFinish::StopToken)));
        assert_eq!(complete.bytes().unwrap(), b"A");
        assert!(host.decoder_inspection().unwrap().numerical.position > numerical.position);
        assert_eq!(host.inspect().executions, 0);
    }
}

#[test]
fn native_contract_substitutions_refuse_before_replay_cleanup_or_fence() {
    let root = Directory::new();
    let (host, _) = seed_pending(&root, false);
    let requirements = expected(&host, false);
    let anchor = host.history_anchor().unwrap();
    let canonical = bytes(&host);
    drop(host);
    let pending = root.store().join("delivery.pending");
    fs::write(&pending, b"retain unacknowledged staging").unwrap();
    for variant in 0..7 {
        let mut bad = requirements.clone();
        match variant {
            0 => bad.topology.initial = graph(2),
            1 => bad.topology.current = graph(2),
            2 => bad.oversight.guards.source = None,
            3 => bad.oversight.guards.decoder = Some(fixtures::config(2.5, 65)),
            4 => bad.oversight.guards.stream = None,
            5 => bad.oversight.guards.campaigns = Some(
                crate::action::consequence::delivery::persistent::observed::guarded::FileCampaignRequirement {
                    limits: ReplayLimits { cases: 16, input_bytes: 65536 }, max_campaigns: 4,
                }),
            _ => bad.oversight.credential_epoch = Some(
                crate::action::consequence::delivery::persistent::observed::guarded::FileCredentialEpoch {
                    generation: 1, revoked: true,
                }),
        }
        assert!(begin(&root, false, &bad, &anchor).is_err());
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&pending).unwrap(),
            b"retain unacknowledged staging"
        );
    }
    // Selecting plain publication cannot accept a hidden witness contract, or
    // vice versa, even if its topology/source/model requirements all match.
    assert!(begin(&root, true, &requirements, &anchor).is_err());
    let run = begin(&root, false, &requirements, &anchor).unwrap();
    assert_eq!(run.progress().attempted_events, 0);
    drop(run);
    assert_eq!(
        fs::read(&pending).unwrap(),
        b"retain unacknowledged staging"
    );
}

#[test]
fn unsupported_installed_campaign_is_not_silently_recovered_without_its_guard() {
    let root = Directory::new();
    let (mut host, _) = create(&root, false);
    host.enable_policy_campaigns(
        host.revision(),
        ReplayLimits {
            cases: 16,
            input_bytes: 65536,
        },
        4,
    )
    .unwrap();
    let requirements = expected(&host, false);
    let anchor = host.history_anchor().unwrap();
    let before = bytes(&host);
    drop(host);
    assert!(begin(&root, false, &requirements, &anchor).is_err());
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        before
    );
}

#[test]
fn complete_topology_availability_or_counter_mismatch_latches_before_any_finalizer() {
    for floor in [false, true] {
        let root = Directory::new();
        let (host, _) = seed_pending(&root, false);
        let mut requirements = expected(&host, false);
        let anchor = host.history_anchor().unwrap();
        let before = bytes(&host);
        if floor {
            requirements.oversight.minimum.authority_epoch += 100;
        } else {
            requirements.topology.available = false;
        }
        drop(host);
        let pending = root.store().join("delivery.pending");
        fs::write(&pending, b"leave staging intact").unwrap();
        let mut run = begin(&root, false, &requirements, &anchor).unwrap();
        let result = run.advance(0, MAX_JOURNAL_EVENTS);
        let error = if floor { Error::Stale } else { Error::Binding };
        assert_eq!(result, Err(error.into()));
        assert_eq!(
            run.progress().status,
            FileGeneratedSourceRecoveryStatus::Failed(error)
        );
        assert_eq!(
            run.advance(run.progress().replayed_events, 1),
            Err(error.into())
        );
        assert_eq!(run.stop_request(701), Err(error.into()));
        assert!(run.finish().is_err());
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            before
        );
        assert_eq!(fs::read(&pending).unwrap(), b"leave staging intact");
    }
}

#[test]
fn equal_counter_fork_or_missing_native_prefix_fails_the_independent_anchor() {
    let root = Directory::new();
    let (mut host, _) = create(&root, false);
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let requirements = expected(&host, false);
    let anchor = host.history_anchor().unwrap();
    let before = bytes(&host);
    let identity = host.store.identity().to_path_buf();
    let mut fork = host.events.clone();
    *fork.last_mut().unwrap() = Event::Core(BaseEvent::Time(ElapsedTick(2)));
    let fork = journal::encode(&profile(), &identity, &fork).unwrap();
    drop(host);
    fs::write(identity.join(storage::CANONICAL), &fork).unwrap();
    fs::write(identity.join("delivery.pending"), b"fork sentinel").unwrap();
    assert!(begin(&root, false, &requirements, &anchor).is_err());
    assert_eq!(fs::read(identity.join(storage::CANONICAL)).unwrap(), fork);
    assert_eq!(
        fs::read(identity.join("delivery.pending")).unwrap(),
        b"fork sentinel"
    );
    fs::write(identity.join(storage::CANONICAL), &before).unwrap();
    assert!(begin(&root, false, &requirements, &anchor).is_ok());
}

#[test]
fn cancellation_and_swapped_canonical_preserve_staging_without_leaking_roles() {
    let root = Directory::new();
    let (host, _) = seed_pending(&root, false);
    let requirements = expected(&host, false);
    let anchor = host.history_anchor().unwrap();
    let before = bytes(&host);
    drop(host);
    let pending = root.store().join("delivery.pending");
    fs::write(&pending, b"never clean cancellation").unwrap();
    for ready in [false, true] {
        let mut run = begin(&root, false, &requirements, &anchor).unwrap();
        if ready {
            advance(&mut run);
        }
        assert_eq!(
            run.cancel().status,
            FileGeneratedSourceRecoveryStatus::Cancelled
        );
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            before
        );
        assert_eq!(fs::read(&pending).unwrap(), b"never clean cancellation");
    }
    let mut run = begin(&root, false, &requirements, &anchor).unwrap();
    advance(&mut run);
    let mut changed = before.clone();
    changed.push(0);
    fs::write(root.store().join(storage::CANONICAL), &changed).unwrap();
    assert!(matches!(
        run.finish(),
        Err(JournalError::Contract(Error::Binding))
    ));
    assert_eq!(
        fs::read(root.store().join(storage::CANONICAL)).unwrap(),
        changed
    );
    assert_eq!(fs::read(&pending).unwrap(), b"never clean cancellation");
}

#[test]
fn native_mediated_recovery_barriers_never_return_partial_custody() {
    for barrier in [
        JournalIo::Stage,
        JournalIo::Write,
        JournalIo::FileSync,
        JournalIo::Rename,
        JournalIo::DirectorySync,
    ] {
        let root = Directory::new();
        let (host, _) = seed_pending(&root, false);
        let requirements = expected(&host, false);
        let anchor = host.history_anchor().unwrap();
        let before = bytes(&host);
        let fenced = journal::encode_appended(
            &profile(),
            host.store.identity(),
            &host.events,
            &Event::Core(BaseEvent::Fence),
        )
        .unwrap();
        drop(host);
        let mut run = begin(&root, false, &requirements, &anchor).unwrap();
        advance(&mut run);
        run.fail_storage_once(barrier);
        assert!(matches!(run.finish(), Err(JournalError::Io(error)) if error.operation == barrier));
        assert_eq!(
            fs::read(root.store().join(storage::CANONICAL)).unwrap(),
            if barrier == JournalIo::DirectorySync {
                fenced
            } else {
                before
            }
        );
    }
}

#[test]
fn guarded_native_stop_keeps_unknown_effect_and_numerical_work_charged() {
    let root = Directory::new();
    let (mut host, roles) = create(&root, false);
    let captured = host
        .refresh_file_source(host.revision(), &mut source(&root), ElapsedTick(1))
        .unwrap();
    certify(&mut host, &roles.topology_observer, graph(1));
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
    let before = host.inspect();
    assert_eq!(
        before.control.ledger.stages.get(&attempt),
        Some(&ActionState::Unknown)
    );
    assert!(before.control.ledger.charged > 0);
    let numerical = host.decoder_inspection().unwrap().numerical;
    let requirements = expected(&host, false);
    let anchor = host.history_anchor().unwrap();
    drop(host);
    let mut run = begin(&root, false, &requirements, &anchor).unwrap();
    advance(&mut run);
    assert_eq!(
        run.inner
            .verified_guarded_machine()
            .unwrap()
            .broker
            .hosted_decoder()
            .unwrap(),
        numerical
    );
    let stop = run.stop_request(701).unwrap();
    let result = run.finish_admission_stop(stop).unwrap();
    assert_eq!(result.appended_events(), 2);
    assert_eq!(result.snapshot().revision, before.revision + 2);
    assert_eq!(
        result.snapshot().control.ledger.charged,
        before.control.ledger.charged
    );
    assert_eq!(
        result.snapshot().control.ledger.stages,
        before.control.ledger.stages
    );
    assert_eq!(result.snapshot().executions, 0);
    assert!(!result.progress().drained());
    let mut stopped = requirements;
    stopped.topology.available = false;
    let mut retry = begin(&root, false, &stopped, result.history_anchor()).unwrap();
    advance(&mut retry);
    assert_eq!(retry.stop_request(702), Err(Error::Duplicate.into()));
    assert_eq!(retry.stop_request(701).unwrap(), stop);
    let repeated = retry.finish_admission_stop(stop).unwrap();
    assert_eq!(repeated.appended_events(), 0);
    assert_eq!(repeated.snapshot(), result.snapshot());
    assert_eq!(repeated.history_anchor(), result.history_anchor());
}
