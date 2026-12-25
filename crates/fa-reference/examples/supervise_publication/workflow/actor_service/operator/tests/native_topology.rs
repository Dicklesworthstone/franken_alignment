//! Native topology admission is explicit and retains every independent budget
//! and role check. The resident service regressions exercise the quiet window.
use super::*;
use crate::workflow::actor_service::governor::Settings as GovernorSettings;

fn selected(fixture: &Fixture) -> Settings {
    let base = profile_json(&fixture.settings.socket, fixture.settings.operator, 0, 0);
    Settings::decode(base.replacen('{', concat!(
        r#"{"topology_control":{"queries":4,"operations":1,"pause_after_sampled_draws":0,"successors":[],"authority":"control_original_topology"},"#,
        r#""policy_promotion":{"queries":4,"max_replay_events":1024,"numerical_replay_events":1024,"authority":"promote_approved_policy"},"#,
    ), 1).as_bytes()).unwrap()
}

fn governor(fixture: &Fixture) -> GovernorSettings {
    let identity = fixture.actor.supervisor;
    let pid = identity.pid().unwrap();
    let peer = if pid < i32::MAX as u32 {
        pid + 1
    } else {
        pid - 1
    };
    GovernorSettings::decode(format!(
        r#"{{"schema":"fa.policy-governor-service/1","scope":{{"tenant":1,"principal":2,"run":3,"branch":4,"authority":5}},
        "socket":"{}","supervisor":{{"uid":{},"gid":{},"pid":{pid}}},
        "governor":{{"uid":{},"gid":{},"pid":{peer}}},
        "candidate_limit":8,"connection_limit":6,"exchange_limit":24,"runtime_ms":15000,"poll_ms":1,
        "campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":8}},"campaign_limit":8,"report_bytes":1048576,
        "numerical_replay":{{"max_replay_events":1024,"events":2048}}}}"#,
        fixture._root.0.join("operators/governor.sock").display(),
        identity.uid(), identity.gid(), identity.uid(), identity.gid(),
    ).as_bytes()).unwrap()
}

#[test]
fn native_topology_selection_requires_its_explicit_finite_boundary_admission() {
    let fixture = Fixture::new(1, 0);
    let settings = selected(&fixture);
    let files = fixture.files();
    settings
        .check_governed_generated_topology_operator()
        .unwrap();
    settings
        .check_generated_topology_host(&fixture.config, &fixture.actor, &fixture.reviewer, &[])
        .unwrap();

    // Existing generic routes cannot create an unconsumed topology grant.
    assert!(settings.check_ordinary_operator().is_err());
    assert!(settings.check_generated_operator().is_err());
    assert!(settings.check_governed_generated_operator().is_err());
    assert!(
        settings
            .check_host(&fixture.config, &fixture.actor, &fixture.reviewer, &[],)
            .is_err()
    );
    settings.check_governed_learned_operator().unwrap();

    let mut absent = settings.clone();
    absent.topology_control = None;
    absent.check_governed_generated_operator().unwrap();
    assert!(absent.check_governed_generated_topology_operator().is_err());
    let mut late = settings.clone();
    late.topology_control
        .as_mut()
        .unwrap()
        .pause_after_sampled_draws = 1;
    // Nonzero boundaries belong to explicitly recovered resident Messages.
    // The actual creation path separately rejects this otherwise valid grant.
    late.check_governed_generated_topology_operator().unwrap();
    late.topology_control
        .as_mut()
        .unwrap()
        .pause_after_sampled_draws = u64::MAX;
    assert!(late.check_governed_generated_topology_operator().is_err());
    let mut ungoverned = settings.clone();
    ungoverned.policy_promotion = None;
    assert!(
        ungoverned
            .check_governed_generated_topology_operator()
            .is_err()
    );
    let mut unpaid = settings.clone();
    unpaid
        .policy_promotion
        .as_mut()
        .unwrap()
        .numerical_replay_events = None;
    assert!(unpaid.check_governed_generated_topology_operator().is_err());
    assert_eq!(fixture.files(), files);
    assert!(!settings.socket.exists());
}

#[test]
fn native_topology_selection_retains_numerical_budgets_and_exact_host_custody() {
    let fixture = Fixture::new(1, 0);
    let settings = selected(&fixture);
    let files = fixture.files();
    let base = profile_json(&fixture.settings.socket, fixture.settings.operator, 0, 0);
    let unpaid = base.replacen(
        '{',
        r#"{"fence":{"max_replay_events":1024,"authority":"stop_original_admission"},"#,
        1,
    );
    let mut with_fence = Settings::decode(unpaid.as_bytes()).unwrap();
    with_fence.topology_control = settings.topology_control.clone();
    with_fence.policy_promotion = settings.policy_promotion.clone();
    assert!(
        with_fence
            .check_governed_generated_topology_operator()
            .is_err()
    );
    with_fence.fence.as_mut().unwrap().numerical_replay_events = Some(1024);
    with_fence
        .check_governed_generated_topology_operator()
        .unwrap();

    let mut foreign = settings.clone();
    foreign.scope.branch += 1;
    assert!(
        foreign
            .check_generated_topology_host(&fixture.config, &fixture.actor, &fixture.reviewer, &[],)
            .is_err()
    );
    let mut actor_alias = settings.clone();
    actor_alias.socket = fixture.actor.socket.clone();
    assert!(
        actor_alias
            .check_generated_topology_host(&fixture.config, &fixture.actor, &fixture.reviewer, &[],)
            .is_err()
    );
    assert!(
        settings
            .check_generated_topology_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &[settings.socket.as_path()],
            )
            .is_err()
    );
    settings
        .check_generated_topology_host(&fixture.config, &fixture.actor, &fixture.reviewer, &[])
        .unwrap();
    assert_eq!(fixture.files(), files);
    assert!(!settings.socket.exists());
}

#[test]
fn native_topology_governor_keeps_independent_work_credentials_and_resident_schedule() {
    let fixture = Fixture::new(1, 0);
    let operator = selected(&fixture);
    let governor = governor(&fixture);
    let requests = [fixture.actor.request, fixture.actor.request + 1];
    let files = fixture.files();
    governor
        .check_generated_topology_host(
            &fixture.config,
            &fixture.actor,
            &fixture.reviewer,
            &operator,
            &requests,
        )
        .unwrap();
    assert!(
        governor
            .check_generated_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    assert!(
        governor
            .check_generated_recovery_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    assert!(
        governor
            .check_generated_topology_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests[..1],
            )
            .is_err()
    );
    let mut unpaid = governor.clone();
    unpaid.numerical_replay = None;
    assert!(
        unpaid
            .check_generated_topology_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    let mut overlapping = governor.clone();
    overlapping.governor = operator.operator;
    assert!(
        overlapping
            .check_generated_topology_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    governor
        .check_generated_topology_host(
            &fixture.config,
            &fixture.actor,
            &fixture.reviewer,
            &operator,
            &requests,
        )
        .unwrap();
    assert_eq!(fixture.files(), files);
    assert!(!governor.socket.exists() && !operator.socket.exists());
}

#[test]
fn recovered_native_topology_governor_keeps_independent_work_and_exact_remaining_schedule() {
    let fixture = Fixture::new(1, 0);
    let mut operator = selected(&fixture);
    operator
        .topology_control
        .as_mut()
        .unwrap()
        .pause_after_sampled_draws = 2;
    let governor = governor(&fixture);
    let files = fixture.files();
    let requests = [fixture.actor.request];
    governor
        .check_generated_topology_recovery_host(
            &fixture.config,
            &fixture.actor,
            &fixture.reviewer,
            &operator,
            &requests,
        )
        .unwrap();
    assert!(
        governor
            .check_generated_topology_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    assert!(
        governor
            .check_generated_recovery_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    for schedule in [
        vec![],
        vec![0],
        vec![fixture.actor.request + 1],
        vec![fixture.actor.request, fixture.actor.request],
    ] {
        assert!(
            governor
                .check_generated_topology_recovery_host(
                    &fixture.config,
                    &fixture.actor,
                    &fixture.reviewer,
                    &operator,
                    &schedule,
                )
                .is_err()
        );
    }
    let mut unpaid = governor.clone();
    unpaid.numerical_replay = None;
    assert!(
        unpaid
            .check_generated_topology_recovery_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    let mut overlapping = governor.clone();
    overlapping.governor = operator.operator;
    assert!(
        overlapping
            .check_generated_topology_recovery_host(
                &fixture.config,
                &fixture.actor,
                &fixture.reviewer,
                &operator,
                &requests,
            )
            .is_err()
    );
    assert_eq!(fixture.files(), files);
    assert!(!governor.socket.exists() && !operator.socket.exists());
}
