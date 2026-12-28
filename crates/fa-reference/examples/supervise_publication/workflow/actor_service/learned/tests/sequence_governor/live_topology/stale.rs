//! Original source succession invalidates previously reviewed policy authority.
//! These are real retained publication cases; the sibling command test covers
//! independent authenticated governor, operator and human transport custody.
use super::*;
use fa_reference::Error;
use fa_reference::action::consequence::{
    delivery::persistent::{
        JournalError,
        governance::PolicyUpdate,
        observed::guarded::FileCampaignRequirement,
        requests::actor::{
            FilePolicyPromotionBlockReason, FilePolicyPromotionError, FilePolicyPromotionRequest,
            FileTopologyOutcome,
        },
    },
    mediation::CutCheck,
    oversight::policy_governance::CampaignDisposition,
    policy_campaign::ReplayLimits,
};
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;

const OLD_CAMPAIGN: u64 = 1970;
const OLD_PROMOTION: u64 = 1971;
const FRESH_CAMPAIGN: u64 = 1974;
const FRESH_PROMOTION: u64 = 1975;
const PENDING_CAMPAIGN: u64 = 1976;
const PROMOTION_EVENTS: usize = 4096;

#[test]
fn source_rebind_preserves_campaign_history_but_requires_a_fresh_governed_promotion() {
    let root = Root::new();
    let (mut config, _paths, mut entries, successor) = topology_selected(&root);
    let requirement = FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    };
    let first = &mut entries[0].loaded;
    campaigns::admit_selected(first, requirement).unwrap();
    first.anchor_output = Some(root.0.join("history-1.bin"));
    topology::admit(
        &config,
        first,
        Some(&root.0.join("create-topology.json")),
        topology::Mode::Create,
    )
    .unwrap();
    let limit = deadline();
    let mut control = Control::new(&config, first.request, None).unwrap();
    let (started, governor) =
        topology::start_governed(&config, first, false, &mut control, &limit, &mut || {
            ElapsedTick(1000)
        })
        .unwrap();
    let topology::Started {
        custody: (host, reviewer, _predictor, _identity),
        source,
        ..
    } = started;
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    topology::attach(&mut driver, source).unwrap();
    topology::certify(&mut driver, &limit, &mut || ElapsedTick(1000)).unwrap();
    let mut wire = ActorWire::new(port);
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
    drop((history, wire, human));
    let mut driver = driver.release().into_driver().unwrap();

    let (old_report, pending_report, old_approval, before, numerical_before, recovery_before) = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let current = host.inspect().control;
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
        let current = host.inspect().control;
        let update = PolicyUpdate::new(
            PENDING_CAMPAIGN,
            current.sequence,
            current.ledger.epoch,
            other_candidate,
        )
        .unwrap();
        let revision = host.revision();
        let pending_report = host.request_policy_campaign(revision, &update).unwrap();
        (
            old_report,
            pending_report,
            old_approval,
            host.inspect(),
            host.learned_generation_inspection().unwrap().numerical,
            host.learned_recovery_usage().unwrap(),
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
        panic!("the valid original campaign must be observable");
    };
    assert!(old_plan.can_promote());
    let old_request = old_plan.request().unwrap();

    let loaded = LoadedAuthorityTopology::from_json_bytes(
        successor.as_bytes(),
        &fs::read(root.0.join("selected-inventory-2.json")).unwrap(),
    )
    .unwrap();
    let work_before = driver.topology().unwrap().source().work();
    let (topology_port, topology_grant) = driver
        .topology_control_port(4, 1, vec![(SUCCESSOR, loaded)])
        .unwrap();
    driver.set_topology_control_opportunity(true).unwrap();
    let Knowledge::Known { value: plan, .. } = topology_port
        .next(
            TOPOLOGY_OPERATION,
            FileTopologyAction::Rebind {
                selection: SUCCESSOR,
            },
        )
        .unwrap()
    else {
        panic!("the original source grant must expose its explicit successor");
    };
    let request = plan.request().unwrap();
    write_complete(&root.0.join("live-1.json"), &successor);
    assert!(matches!(topology_port.apply(request).unwrap(),
        Knowledge::Known { value, .. } if value.outcome() == FileTopologyOutcome::Pending));
    assert_eq!(topology_grant.remaining_operations(), 0);
    let rebound = driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(rebound.outcome(), FileTopologyOutcome::Rebound);
    assert_eq!(driver.topology().unwrap().source().work(), work_before);
    {
        let host = driver.supervisor().host().unwrap();
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert!(host.inspect().control.ledger.epoch > before.control.ledger.epoch);
    }
    let completed = driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(completed.outcome(), FileTopologyOutcome::Completed);
    assert!(matches!(
        completed.refresh().unwrap().checked,
        Some(Ok(CutCheck::Verified(_)))
    ));
    driver.set_topology_control_opportunity(false).unwrap();
    assert_eq!(
        driver.topology().unwrap().source().work().checks,
        work_before.checks + 1
    );

    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let after = host.inspect();
        assert_eq!(
            host.current_policy().unwrap(),
            &config.profile.delivery.policy
        );
        assert!(host.policy_campaigns_required());
        // The graph replacement withdrew both the approval and the open request
        // in its own transaction. Their reports stay readable.
        for campaign in [OLD_CAMPAIGN, PENDING_CAMPAIGN] {
            assert_eq!(
                host.policy_campaign(campaign)
                    .unwrap()
                    .observed_disposition(),
                CampaignDisposition::Revoked
            );
        }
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
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical_before
        );
        assert_eq!(host.learned_recovery_usage().unwrap(), recovery_before);
        assert_eq!(
            governor
                .approve(&mut host, before.revision, &pending_report, false)
                .err(),
            Some(JournalError::Contract(Error::Stale))
        );
    }
    let Knowledge::Known { value: stale, .. } = old_port.next(OLD_CAMPAIGN, OLD_PROMOTION).unwrap()
    else {
        panic!("the withdrawn approval stays readable rather than becoming unavailable");
    };
    assert_eq!(
        stale.block_reason(),
        Some(FilePolicyPromotionBlockReason::CampaignNotApproved)
    );
    assert!(stale.request().is_none());
    assert_eq!(
        old_port.promote(old_request).err(),
        Some(FilePolicyPromotionError::StalePredecessor)
    );
    // Even rewriting the owner predecessor cannot restore the withdrawn
    // approval or create a fresh one.
    let rewritten = FilePolicyPromotionRequest::new(OLD_PROMOTION, stale.basis()).unwrap();
    assert_eq!(
        old_port.promote(rewritten).err(),
        Some(FilePolicyPromotionError::Unsupported)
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
        assert_eq!(fresh.report().cases(), old_report.report().cases());
        assert!(!fresh.report().requires_shadow());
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
        panic!("fresh independent approval after rebind must remain available");
    };
    let needed = usize::try_from(plan.basis().journal_revision).unwrap() + 1;
    assert!(matches!(
        fresh_port.promote(plan.request().unwrap()).unwrap(),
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
        numerical_before
    );
    assert_eq!(host.learned_recovery_usage().unwrap(), recovery_before);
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
    assert_eq!(topology_grant.remaining_operations(), 0);
    assert_eq!(
        driver.topology().unwrap().source().work().checks,
        work_before.checks + 1
    );
}
