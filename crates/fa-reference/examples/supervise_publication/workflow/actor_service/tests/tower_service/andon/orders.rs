//! An operator asks for another review of a held request while an independent evaluator
//! labels it. Real processes, sockets and stores; the judges and the label are synthetic.
use super::super::convening;
use super::super::series::{document, executed, finish, human_for, poll};
use super::final_evaluation::{
    EvaluatorProcess, PEER_ROOT, at, evaluator_profile, send_whole_assessment, wait_for,
    write_assessment,
};
use super::*;
use crate::workflow::actor_service::evaluator;

const EVALUATOR: &str =
    "workflow::actor_service::tests::tower_service::andon::orders::evaluator_in_the_held_turn";

/// Inert under `cargo test`. As a process of its own it labels round 7 while the service's
/// turn is held.
#[test]
fn evaluator_in_the_held_turn() {
    let Some(root) = std::env::var_os(PEER_ROOT).map(PathBuf::from) else {
        return;
    };
    wait_for(&root.join("order.planned"));
    let settings = evaluator::Settings::read(&root.join("evaluator.json")).unwrap();
    write_assessment(&root, 7);
    fs::write(root.join("assessment.ready"), b"not sent yet").unwrap();
    wait_for(&root.join("turn.held"));
    let answer = send_whole_assessment(&root, &settings, "assessment.queued").unwrap();
    let applied = parse(&answer);
    assert_eq!(at(&applied, &["status"]).as_str(), Some("applied"));
}

/// The service serves the operator before the evaluator. So it takes the order, and the
/// label then changes the history on which the order was given.
#[test]
fn an_order_that_a_label_overtakes_in_the_same_turn_costs_the_order_and_not_the_run() {
    let root = Directory::new();
    let mut config = convening::held_config(&root);
    config.timing.runtime_ms = 60_000;
    evidence(&root, &config);
    let (mut actor, reviewer) = profiles(&root, &config);
    actor.runtime_ms = 60_000;
    let operator = convening::settings(&root, &config, 2);
    let peer = EvaluatorProcess::start_as(EVALUATOR, &root, "order", 7);
    let evaluator = evaluator_profile(&root, &actor, peer.pid(), 2);
    let settings = settings();
    let output = root.0.join("orders.anchor");
    let scope = config.profile.delivery.scope;
    let expiry = crate::workflow::clock().0 + 60_000;
    let proposal = document(&config, 7, 1, "6669727374").replace(
        "\"deadline\":\"100000\"",
        &format!("\"deadline\":\"{expiry}\""),
    );
    let poll = poll(&config, 7);
    let people = std::thread::spawn({
        let (actor, operator, human_profile) = (actor.clone(), operator.clone(), reviewer.clone());
        let root = root.0.clone();
        move || {
            let mut actor = connect(&actor);
            let mut operator = convening::connect_operator(&operator);
            raw_exchange(&mut actor, &proposal);
            let plan = convening::held_plan(&mut operator, scope, 7, 8);
            let first = convening::action(scope, &plan);
            fs::write(root.join("order.planned"), b"round 7 is held").unwrap();
            wait_for(&root.join("turn.held"));
            raw_send(&mut operator, &first);
            fs::write(root.join("order.queued"), b"complete order").unwrap();
            convening::outcome(&raw_answer(&mut operator), "pending");
            let lost = convening::failed(&mut operator, &first);
            assert!(!human_profile.socket(7).exists());
            fs::write(root.join("helpers-restored"), b"available again").unwrap();
            let plan = convening::held_plan(&mut operator, scope, 7, 9);
            let second = convening::action(scope, &plan);
            convening::outcome(&raw_exchange(&mut operator, &second), "pending");
            let human = human_for(human_profile, 7);
            assert!(executed(&finish(&mut actor, &proposal, &poll)));
            human.join().unwrap();
            convening::outcome(&raw_exchange(&mut operator, &second), "opened");
            assert_eq!(raw_exchange(&mut operator, &first), lost);
        }
    });
    let ready = root.0.join("assessment.ready");
    let mut held = false;
    let result = service::serve(
        config,
        &actor,
        &reviewer,
        None,
        service::Selection {
            settings: &settings,
            mode: service::Mode::Create(&output),
            requests: &[7],
            generation: GENERATION,
            governor: None,
            operator: Some(&operator),
            evaluator: Some(&evaluator),
            prechecks: None,
            inputs: &[],
        },
        || {
            if !held && ready.exists() {
                // The service asks for the time before each turn and waits for the answer.
                // The label and the order are both there when this turn starts.
                held = true;
                fs::write(root.0.join("turn.held"), b"no turn starts now").unwrap();
                wait_for(&root.0.join("assessment.queued"));
                wait_for(&root.0.join("order.queued"));
            }
            crate::workflow::clock()
        },
    );
    people.join().unwrap();
    peer.finish();
    result.unwrap();
    let config = configured(&root);
    let saved = inspect(&config, &settings, &output);
    let journal = &saved.credibility.journal;
    assert_eq!((journal.executions, journal.control.ledger.charged), (1, 7));
    assert!(journal.stop.is_none());
    // The label has counted, and it is the only one.
    assert_eq!(saved.credibility.report.retained_cases, 2);
    assert_eq!(saved.credibility.report.pending_cases, 1);
    assert_eq!(saved.credibility.report.lifetime_false_stops, 1);
    let runs = convening::runs(&root.0.join("held-helper-runs"));
    assert_eq!(runs, BTreeMap::from([(7, 2), (9, 2)]));
}
