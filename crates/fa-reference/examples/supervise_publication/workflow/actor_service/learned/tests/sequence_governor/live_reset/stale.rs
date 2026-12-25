//! Real retained campaigns across an original second-message stream reset.
//! Native ownership exercises stale-key refusal; the sibling command tests
//! separately establish authenticated governor and human process boundaries.
use super::*;
use fa_reference::Error;
use fa_reference::action::consequence::{
    delivery::persistent::{
        JournalError,
        governance::PolicyUpdate,
        observed::{guarded::FileCampaignRequirement, narrowing::FileAuthorityNarrowRequest},
        requests::actor::{
            FilePolicyPromotionBlockReason, FilePolicyPromotionError, FilePolicyPromotionRequest,
            FileStreamResetOutcome, FileStreamResetSelection,
        },
    },
    gate::ReviewBinding,
    oversight::policy_governance::CampaignDisposition,
    policy_campaign::ReplayLimits,
};

const OLD_CAMPAIGN: u64 = 1970;
const OLD_PROMOTION: u64 = 1971;
const NARROW: u64 = 1972;
const RESET: u64 = 1973;
const FRESH_CAMPAIGN: u64 = 1974;
const FRESH_PROMOTION: u64 = 1975;
const PENDING_CAMPAIGN: u64 = 1976;
const PROMOTION_EVENTS: usize = 4096;

#[test]
fn reset_invalidates_retained_governor_reports_and_keys_without_replenishing_original_work() {
    let root = Root::new();
    let (mut config, paths, mut entries) = reset_selected(&root);
    // This checkpoint follows a real first publication. Its four-position
    // original cache needs eight K/V audit rows, not the first prompt's four.
    let monitor = root.0.join("learned-monitor.json");
    let original = fs::read_to_string(&monitor).unwrap();
    assert!(original.contains("\"rows\":4"));
    fs::write(&monitor, original.replacen("\"rows\":4", "\"rows\":8", 1)).unwrap();
    for (entry, path) in entries.iter_mut().zip(&paths) {
        entry.loaded = recipe::load(path, &config, true).unwrap();
    }
    let requirement = FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    };
    entries[0].loaded.expected_campaigns = Some(requirement);
    entries[0].loaded.creation_campaigns = Some(requirement);
    let first = &entries[0].loaded;
    let ((host, reviewer, _predictor, _identity), governor) =
        recovery::create_governed(&config, first).unwrap();
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let limit = deadline();
    let mut control = Control::new(&config, first.request, None).unwrap();
    assert!(
        generate(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &limit,
            &mut || ElapsedTick(1000)
        )
        .unwrap()
    );
    submit(
        &mut driver,
        &mut wire,
        &mut config,
        first,
        &limit,
        &mut || ElapsedTick(1000),
    )
    .unwrap();
    let (mut driver, history) =
        native::review_current(&mut config, first, &reviewer, driver, &limit);
    let human = native::approve(&mut driver, &mut config, &reviewer, first.request);
    native::publish(&mut driver, &mut config, &human);
    assert!(executed(&mut wire, first.request));
    drop((history, wire));

    // The next actor request is deliberately never submitted. Capture the
    // actual confirmed-message boundary before its first sampled continuation.
    refresh(&mut driver, &mut config, &limit, &mut || ElapsedTick(1000)).unwrap();
    let saved = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let continuation = host.prepare_learned_text_stream_continuation(1, 2).unwrap();
        let revision = host.revision();
        host.begin_learned_text_stream_continuation(revision, continuation)
            .unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
        let revision = host.revision();
        let epoch = host.inspect().control.ledger.epoch;
        host.capture_learned_stream_checkpoint(revision, 1, numerical.actor_revision, epoch)
            .unwrap()
    };
    refresh(&mut driver, &mut config, &limit, &mut || ElapsedTick(1000)).unwrap();
    let (first_incident, old_report, pending_report, old_approval, before, numerical_before) = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let revision = host.revision();
        host.advance_learned_generation(revision, numerical.actor_revision, numerical.position)
            .unwrap()
            .unwrap();
        let state = host.inspect();
        let restriction = FileAuthorityNarrowRequest::new(
            NARROW,
            state.control.sequence,
            state.control.ledger.epoch,
            vec![state.target],
        )
        .unwrap();
        let revision = host.revision();
        host.narrow_authority(revision, restriction).unwrap();
        let current = host.inspect().control;
        let first_incident = current.sequence;
        assert!(first_incident > saved.info().control_sequence);
        let update = PolicyUpdate::new(
            OLD_CAMPAIGN,
            current.sequence,
            current.ledger.epoch,
            policy(),
        )
        .unwrap();
        let revision = host.revision();
        let old_report = host.request_policy_campaign(revision, &update).unwrap();
        assert_eq!(old_report.report().cases().len(), 2);
        assert!(!old_report.report().requires_shadow());
        let revision = host.revision();
        let old_approval = governor
            .approve(&mut host, revision, &old_report, false)
            .unwrap();
        let other_candidate = Policy::new(
            2,
            vec![
                Predicate::ExactValue {
                    key: 7,
                    value: b"ok".to_vec(),
                },
                Predicate::PayloadAtMost(255),
                Predicate::UnitsAtMost(512),
                Predicate::All(vec![0, 1, 2]),
            ],
        )
        .unwrap();
        let update = PolicyUpdate::new(
            PENDING_CAMPAIGN,
            current.sequence,
            current.ledger.epoch,
            other_candidate,
        )
        .unwrap();
        let revision = host.revision();
        let pending_report = host.request_policy_campaign(revision, &update).unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (5, 3));
        (
            first_incident,
            old_report,
            pending_report,
            old_approval,
            host.inspect(),
            numerical,
        )
    };
    let (old_port, old_grant) = driver
        .supervisor()
        .policy_promotion_port_with_numerical_budget(
            old_approval,
            4,
            PROMOTION_EVENTS,
            PROMOTION_EVENTS,
        )
        .unwrap();
    let Knowledge::Known {
        value: old_plan, ..
    } = old_port.next(OLD_CAMPAIGN, OLD_PROMOTION).unwrap()
    else {
        panic!("the real pre-reset approval must be observable");
    };
    assert!(old_plan.can_promote());
    let old_request = old_plan.request().unwrap();
    let reset_events = usize::try_from(before.revision).unwrap() + 8;
    let (reset_port, reset_grant) = driver
        .supervisor()
        .learned_stream_reset_port(4, 1, reset_events, 2 * reset_events, reset_budget())
        .unwrap();
    driver
        .supervisor_mut()
        .set_stream_reset_opportunity(true)
        .unwrap();
    let selection = FileStreamResetSelection::new(
        1,
        first_incident,
        ReviewBinding {
            round: RESET,
            reducer_generation: 1,
            evidence_root: [9; 32],
        },
        vec![before.target],
        reset_budget(),
    )
    .unwrap();
    let Knowledge::Known { value: plan, .. } = reset_port.next(RESET, selection).unwrap() else {
        panic!("the original selected second-message checkpoint must be observable");
    };
    assert!(plan.can_reset(), "{plan:?}");
    let request = plan.request().unwrap();
    let Knowledge::Known { value: queued, .. } = reset_port.reset(request.clone()).unwrap() else {
        panic!("original reset enqueue must be acknowledged");
    };
    assert_eq!(queued.outcome(), FileStreamResetOutcome::Pending);
    assert_eq!(reset_grant.remaining_operations(), 0);
    assert_eq!(reset_grant.remaining_numerical_replay_events(), 0);
    let mut completed = None;
    for _ in 0..4 * reset_events + 16 {
        let receipt = driver
            .supervisor_mut()
            .advance_stream_reset(1)
            .unwrap()
            .unwrap();
        assert_ne!(
            receipt.outcome(),
            FileStreamResetOutcome::Failed,
            "{receipt:?}"
        );
        if receipt.outcome() == FileStreamResetOutcome::Completed {
            completed = Some(receipt);
            break;
        }
    }
    let completed = completed.expect("original finite reset replay must reach completion");
    assert!(
        completed
            .completion()
            .unwrap()
            .as_ref()
            .unwrap()
            .control()
            .restored
    );
    driver
        .supervisor_mut()
        .set_stream_reset_opportunity(false)
        .unwrap();

    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let (numerical_after, recovery_after) = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let after = host.inspect();
        assert_eq!(
            host.current_policy().unwrap(),
            &config.profile.delivery.policy
        );
        assert!(host.policy_campaigns_required());
        assert_eq!(
            host.policy_campaign(OLD_CAMPAIGN)
                .unwrap()
                .observed_disposition(),
            CampaignDisposition::Approved
        );
        assert_eq!(
            host.policy_campaign(PENDING_CAMPAIGN)
                .unwrap()
                .observed_disposition(),
            CampaignDisposition::Pending
        );
        assert_eq!(
            host.policy_campaign(OLD_CAMPAIGN).unwrap().report(),
            old_report.report()
        );
        assert_eq!(
            host.policy_campaign(PENDING_CAMPAIGN).unwrap().report(),
            pending_report.report()
        );
        assert_eq!(
            (
                after.executions,
                &after.payload,
                after.control.ledger.charged
            ),
            (
                before.executions,
                &before.payload,
                before.control.ledger.charged
            )
        );
        assert_eq!(after.control.ledger.reserved, 0);
        assert!(after.control.ledger.epoch > before.control.ledger.epoch);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
        assert_eq!(numerical.cumulative_work, numerical_before.cumulative_work);
        let usage = host.learned_recovery_usage().unwrap();
        assert_eq!(usage.restart_attempts, 1);
        assert!(usage.completed_audit.monitor_encoded_bytes > 0);
        // This was a valid pending report at the actual last pre-reset cut.
        // Reusing that cut cannot approve it after the reset's durable events.
        assert_eq!(
            governor
                .approve(&mut host, before.revision, &pending_report, false)
                .err(),
            Some(JournalError::Contract(Error::Stale))
        );
        (numerical, usage)
    };
    let Knowledge::Known { value: stale, .. } = old_port.next(OLD_CAMPAIGN, OLD_PROMOTION).unwrap()
    else {
        panic!("stale evidence remains historical, not unavailable");
    };
    assert_eq!(
        stale.block_reason(),
        Some(FilePolicyPromotionBlockReason::StaleCampaign)
    );
    assert!(stale.request().is_none());
    assert_eq!(
        old_port.promote(old_request).err(),
        Some(FilePolicyPromotionError::StalePredecessor)
    );
    // Even supplying the genuinely CURRENT owner basis cannot repair the old
    // campaign's original actor/control/corpus stamp or mint a new approval.
    let rewritten = FilePolicyPromotionRequest::new(OLD_PROMOTION, stale.basis()).unwrap();
    assert_eq!(
        old_port.promote(rewritten).err(),
        Some(FilePolicyPromotionError::StalePredecessor)
    );
    assert_eq!(old_grant.remaining_operations(), 1);
    assert_eq!(
        old_grant.remaining_numerical_replay_events(),
        Some(PROMOTION_EVENTS)
    );
    assert_eq!(
        fs::read(config.store.join("delivery.bin")).unwrap(),
        canonical
    );

    // A new campaign over the SAME real retained cases can still be explicitly
    // approved by the original governor. Its promotion has its own paid grant.
    let approval = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let current = host.inspect().control;
        let update = PolicyUpdate::new(
            FRESH_CAMPAIGN,
            current.sequence,
            current.ledger.epoch,
            policy(),
        )
        .unwrap();
        let revision = host.revision();
        let fresh = host.request_policy_campaign(revision, &update).unwrap();
        assert_eq!(fresh.report(), old_report.report());
        let revision = host.revision();
        governor
            .approve(&mut host, revision, &fresh, false)
            .unwrap()
    };
    let (fresh_port, fresh_grant) = driver
        .supervisor()
        .policy_promotion_port_with_numerical_budget(
            approval,
            2,
            PROMOTION_EVENTS,
            PROMOTION_EVENTS,
        )
        .unwrap();
    let Knowledge::Known { value: plan, .. } =
        fresh_port.next(FRESH_CAMPAIGN, FRESH_PROMOTION).unwrap()
    else {
        panic!("new independently approved campaign must remain available");
    };
    let needed = usize::try_from(plan.basis().journal_revision).unwrap() + 1;
    let request = plan
        .request()
        .expect("new post-reset approval must pass its full stamp");
    assert!(matches!(
        fresh_port.promote(request).unwrap(),
        Knowledge::Known { .. }
    ));
    assert_eq!(fresh_grant.remaining_operations(), 0);
    assert_eq!(
        fresh_grant.remaining_numerical_replay_events(),
        Some(PROMOTION_EVENTS - needed)
    );
    let host = driver.supervisor().host().unwrap();
    assert_eq!(host.current_policy().unwrap(), &policy());
    assert_eq!(
        host.policy_campaign(FRESH_CAMPAIGN)
            .unwrap()
            .observed_disposition(),
        CampaignDisposition::Promoted
    );
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical_after
    );
    assert_eq!(host.learned_recovery_usage().unwrap(), recovery_after);
    assert_eq!(host.inspect().executions, 1);
    assert_eq!(
        host.inspect().control.ledger.charged,
        before.control.ledger.charged
    );
    assert_eq!(
        host.stream_snapshot()
            .unwrap()
            .confirmed
            .messages()
            .collect::<Vec<_>>(),
        ["A"]
    );
    assert_eq!(reset_grant.remaining_operations(), 0);
    assert_eq!(reset_grant.remaining_numerical_replay_events(), 0);
}
