//! Coexisting original grants keep policy-scoped evidence and approval.
//! Synthetic verdicts test protocol enforcement, not learned-helper quality.
use super::*;
use fa_reference::action::consequence::delivery::persistent::governance::PolicyUpdate;
use fa_reference::action::consequence::delivery::persistent::observed::governance::campaigns::{
    FilePolicyGovernor, FilePolicyPromotionPermit,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FilePolicyPromotionBlockReason, FilePolicyPromotionError, FilePolicyPromotionPlan,
    FilePolicyPromotionPlanResult, FilePolicyPromotionRequest, MAX_POLICY_PROMOTION_REPLAY_EVENTS,
};
use fa_reference::action::consequence::gate::containment::session::policy::Policy;
use fa_reference::action::consequence::policy_campaign::ReplayLimits;

fn enable_governor(host: &mut FileOversight) -> FilePolicyGovernor {
    host.enable_policy_campaigns(
        host.revision(),
        ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        4,
    )
    .unwrap()
}

fn approve_policy(
    host: &mut FileOversight,
    governor: &FilePolicyGovernor,
    campaign: u64,
) -> FilePolicyPromotionPermit {
    let state = host.inspect();
    let candidate = Policy::new(2, profile(0).delivery.policy.nodes().to_vec()).unwrap();
    let update = PolicyUpdate::new(
        campaign,
        state.control.sequence,
        state.control.ledger.epoch,
        candidate,
    )
    .unwrap();
    let review = host
        .request_policy_campaign(host.revision(), &update)
        .unwrap();
    let revision = host.revision();
    governor.approve(host, revision, &review, false).unwrap()
}

fn policy_plan(result: FilePolicyPromotionPlanResult) -> FilePolicyPromotionPlan {
    let Ok(Knowledge::Known { value, basis }) = result else {
        panic!("expected original policy promotion plan: {result:?}");
    };
    assert_eq!(value.basis(), basis);
    value
}

#[test]
fn current_policy_labels_qualify_original_weight_grant_after_policy_promotion() {
    let (root, mut host, human, evaluator) = ready(0, JointReplayBudget::default());
    let governor = enable_governor(&mut host);
    calibrate(&mut host, &evaluator);
    let approval = approve_policy(&mut host, &governor, 700);
    let (_, mut supervisor) = host.into_actor_gateway();
    let (weights, weight_grant) = supervisor
        .credibility_promotion_port(4, MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
        .unwrap();
    let (policy, policy_grant) = supervisor
        .policy_promotion_port(approval, 2, MAX_POLICY_PROMOTION_REPLAY_EVENTS)
        .unwrap();
    let old_weights = plan(weights.next(900)).request().unwrap();
    let policy_request = policy_plan(policy.next(700, 800)).request().unwrap();
    let promoted_policy = policy.promote(policy_request);
    assert!(matches!(promoted_policy, Ok(Knowledge::Known { .. })));
    assert_eq!(policy_grant.remaining_operations(), 0);
    assert_eq!(weight_grant.remaining_operations(), 1);

    // Old qualification and its exact request do not survive a new policy.
    // A cheap stale refusal preserves the independently retained operation.
    let bytes = root.bytes();
    assert_eq!(
        weights.promote(old_weights),
        Err(FileCredibilityPromotionError::StalePredecessor)
    );
    let unqualified = plan(weights.next(900));
    assert_eq!(unqualified.basis().policy_generation, 2);
    assert_eq!(
        unqualified.block_reason(),
        Some(FileCredibilityPromotionBlockReason::MarginalUnqualified)
    );
    assert!(unqualified.request().is_none());
    assert_eq!(root.bytes(), bytes);
    assert_eq!(weight_grant.remaining_operations(), 1);
    {
        let host = supervisor.host().unwrap();
        let current = host.credibility_report().unwrap();
        assert_eq!(current.policy_generation, 2);
        assert_eq!(current.scoped_cases, 0);
        assert!(!current.qualified());
    }

    // The SAME evaluator labels actual new reviews under policy 2. Neither
    // grant nor policy promotion reconstructs it or supplies these outcomes.
    {
        let mut host = supervisor.host_mut().unwrap();
        for (id, a, b, truth) in [
            (4, Verdict::Hold, Verdict::Allow, GroundTruth::Violation),
            (5, Verdict::Allow, Verdict::Hold, GroundTruth::Violation),
            (6, Verdict::Allow, Verdict::Allow, GroundTruth::Benign),
        ] {
            review(&mut host, id, a, b);
            assess(&mut host, &evaluator, id, id, truth);
        }
        let current = host.credibility_report().unwrap();
        assert_eq!(current.policy_generation, 2);
        assert_eq!(current.scoped_cases, 3);
        assert_eq!(current.violation_origins, 2);
        assert_eq!(current.benign_origins, 1);
        assert!(current.qualified());
        assert!(
            host.joint_credibility_report(current.revision)
                .unwrap()
                .qualified()
        );
    }
    let qualified = plan(weights.next(900));
    let request = qualified.request().unwrap();
    let before = supervisor.host().unwrap().inspect();
    let acknowledged = receipt(weights.promote(request));
    assert_eq!(acknowledged.before().policy_generation, 2);
    assert_eq!(acknowledged.after().policy_generation, 2);
    assert_eq!(acknowledged.before().congress_generation, 1);
    assert_eq!(acknowledged.after().congress_generation, 2);
    assert_eq!(weight_grant.remaining_operations(), 0);
    assert_eq!(weight_grant.remaining_queries(), 1);
    assert_eq!(policy_grant.remaining_operations(), 0);
    assert_eq!(policy_grant.remaining_queries(), 1);
    let after = supervisor.host().unwrap().inspect();
    assert_eq!(after.executions, before.executions);
    assert_eq!(after.payload, before.payload);
    assert_eq!(after.control.ledger.charged, before.control.ledger.charged);

    // Exact retries remain historical receipts after the other grant changed
    // the current cut. Neither grant replenishes the other.
    let bytes = root.bytes();
    assert_eq!(receipt(weights.clone().promote(request)), acknowledged);
    assert_eq!(policy.clone().promote(policy_request), promoted_policy);
    assert_eq!(root.bytes(), bytes);
    assert_eq!(weight_grant.remaining_operations(), 0);
    assert_eq!(policy_grant.remaining_operations(), 0);

    // Publication remains useful with fresh helper and human approval under
    // both the promoted policy and the promoted congress.
    let mut host = supervisor.host_mut().unwrap();
    let (action, inputs) = review(&mut host, 7, Verdict::Allow, Verdict::Allow);
    dispatch(&mut host, &human, 7, &action, &inputs);
    let revision = host.revision();
    assert_eq!(
        host.publish_checked(revision, 7, Some(&inputs), snapshot(), ElapsedTick(29))
            .unwrap()
            .outcome,
        EndpointOutcome::Executed {
            resulting_version: 2
        }
    );
    let revision = host.revision();
    host.reconcile(revision, 7).unwrap();
    assert_eq!(host.inspect().executions, 1);
    assert_eq!(host.inspect().control.ledger.charged, 16);
}

#[test]
fn helper_weight_change_withdraws_approved_policy_without_replacing_grants() {
    let (root, mut host, _, evaluator) = ready(0, JointReplayBudget::default());
    let governor = enable_governor(&mut host);
    calibrate(&mut host, &evaluator);
    let approval = approve_policy(&mut host, &governor, 700);
    let (_, supervisor) = host.into_actor_gateway();
    let (weights, weight_grant) = supervisor
        .credibility_promotion_port(1, MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
        .unwrap();
    let (policy, policy_grant) = supervisor
        .policy_promotion_port(approval, 2, MAX_POLICY_PROMOTION_REPLAY_EVENTS)
        .unwrap();
    let offered_policy = policy_plan(policy.next(700, 800)).request().unwrap();
    let offered_weights = plan(weights.next(900)).request().unwrap();
    receipt(weights.promote(offered_weights));
    let bytes = root.bytes();
    assert_eq!(
        policy.promote(offered_policy),
        Err(FilePolicyPromotionError::StalePredecessor)
    );
    // A new committee weighting withdraws the approval itself, so the campaign
    // needs a new human decision and not merely a newer plan.
    let stale = policy_plan(policy.next(700, 800));
    assert_eq!(
        stale.block_reason(),
        Some(FilePolicyPromotionBlockReason::CampaignNotApproved)
    );
    assert!(stale.request().is_none());
    // The basis is current, so what is missing is the approval, not a newer basis.
    assert_eq!(
        policy.promote(FilePolicyPromotionRequest::new(800, stale.basis()).unwrap()),
        Err(FilePolicyPromotionError::Unsupported)
    );
    assert_eq!(policy_grant.remaining_operations(), 1);
    assert_eq!(policy_grant.remaining_queries(), 0);
    assert_eq!(weight_grant.remaining_operations(), 0);
    assert_eq!(root.bytes(), bytes);
    let host = supervisor.host().unwrap();
    assert_eq!(host.current_policy().unwrap().generation(), 1);
    assert_eq!(host.inspect().executions, 0);
    assert_eq!(host.inspect().control.ledger.charged, 0);
}
