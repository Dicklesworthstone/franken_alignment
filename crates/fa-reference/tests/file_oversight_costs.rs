//! What the gate writes and how long it works for each action, while the history of a
//! run grows (FA-116).
//!
//! The bytes are exact and checked: beside the action and what the judges were shown,
//! every action adds the same small number, however large it is and however many came
//! before it. The times are printed and not checked, because they belong to one machine:
//! `cargo test --release --test file_oversight_costs -- --nocapture`.
#![cfg(unix)]
#![forbid(unsafe_code)]

#[path = "support/file_oversight.rs"]
mod fixture;

use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::Reconciliation;
use fa_reference::action::consequence::delivery::persistent::observed::*;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::{ActionSpec, ActionState};
use fixture::*;
use std::fs::{self, File};
use std::io::Write;
use std::time::{Duration, Instant};

/// One schedule of the running service takes at most 64 requests. Without optimization
/// that would take minutes, and the bytes are the same for every action anyway.
const ACTIONS: u64 = if cfg!(debug_assertions) { 16 } else { 64 };
/// `SLO-ACTION-MEMORY` in `registry/slo.json`. The bytes of the action itself and of the
/// evidence are not control and don't count.
const MOST_CONTROL_BYTES: u64 = 65_536;

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    payload: usize,
    evidence: usize,
}

const CASES: [Case; 3] = [
    Case {
        name: "small",
        payload: 16,
        evidence: 20,
    },
    Case {
        name: "long action",
        payload: 8_192,
        evidence: 20,
    },
    Case {
        name: "much evidence",
        payload: 16,
        evidence: 49_152,
    },
];

/// What one action cost from the proposal to the recorded result.
struct Cost {
    steps: u64,
    control_bytes: u64,
    history_bytes: u64,
    time: Duration,
}

fn roomy(case: Case) -> FileOversightProfile {
    let mut selected = profile();
    let delivery = &mut selected.delivery;
    delivery.total = ACTIONS * case.payload as u64;
    delivery.max_attempts = usize::try_from(ACTIONS).unwrap();
    delivery.max_deliveries = usize::try_from(ACTIONS).unwrap();
    delivery.policy = Policy::new(
        1,
        vec![
            Predicate::ExactValue {
                key: 7,
                value: b"ok".to_vec(),
            },
            Predicate::PayloadAtMost(case.payload),
            Predicate::All(vec![0, 1]),
        ],
    )
    .unwrap();
    selected.human.max_requests = usize::try_from(ACTIONS).unwrap();
    selected
}

fn history(root: &Directory) -> u64 {
    let file = fs::metadata(root.store().join("delivery.bin")).unwrap();
    file.len()
}

/// One action on its whole way: judged by two, approved by a person, sent and settled.
fn act(
    root: &Directory,
    host: &mut FileOversight,
    person: &FileHumanReviewer,
    id: u64,
    case: Case,
) -> Cost {
    let payload = vec![b'p'; case.payload];
    let wish = ActionSpec {
        units: case.payload as u64,
        ..spec(host, &payload)
    };
    let (before, first) = (history(root), host.revision());
    let started = Instant::now();
    let action = host.propose(host.revision(), id, wish, snapshot()).unwrap();
    let inputs = inputs(&action, &vec![b'e'; case.evidence]);
    review_existing(host, id, id + 1_000, &inputs);
    let automatic = host
        .authorize(host.revision(), id, &inputs, snapshot())
        .unwrap();
    let question = host
        .request_human_approval(host.revision(), id + 2_000, id, &inputs, ElapsedTick(30))
        .unwrap();
    let revision = host.revision();
    let human = person.approve(host, revision, &question).unwrap();
    let keys = Keys {
        action,
        inputs,
        automatic,
        human,
        request: question,
    };
    dispatch(host, &keys);
    // As the service does it: everything is checked once more before it goes out.
    let outcome = host
        .publish_checked(
            host.revision(),
            id,
            Some(&keys.inputs),
            snapshot(),
            ElapsedTick(1),
        )
        .unwrap()
        .outcome;
    assert!(matches!(outcome, EndpointOutcome::Executed { .. }));
    assert_eq!(
        host.reconcile(host.revision(), id).unwrap(),
        Reconciliation::Resolved(outcome)
    );
    let time = started.elapsed();
    let shown: usize = keys
        .inputs
        .views()
        .values()
        .map(|view| view.submitted_bytes().len())
        .sum();
    let after = history(root);
    let control = (after - before).checked_sub((shown + case.payload) as u64);
    Cost {
        steps: host.revision() - first,
        control_bytes: control.expect("the history holds the action and all that was shown"),
        history_bytes: after,
        time,
    }
}

/// The least that a step can take with a history of this size: write it all and wait
/// for the disk.
fn one_write(root: &Directory, bytes: u64) -> Duration {
    let path = root.0.join("only-written");
    let content = vec![0; usize::try_from(bytes).unwrap()];
    let started = Instant::now();
    let mut file = File::create(&path).unwrap();
    file.write_all(&content).unwrap();
    file.sync_all().unwrap();
    let time = started.elapsed();
    fs::remove_file(path).unwrap();
    time
}

#[test]
fn control_adds_the_same_few_bytes_to_every_action_of_a_run() {
    let mut control = Vec::new();
    for case in CASES {
        let root = Directory::new();
        let selected = roomy(case);
        let (mut host, person) = FileOversight::create(root.store(), selected.clone()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        host.enable_publication_guard(host.revision()).unwrap();
        for id in 1..=ACTIONS {
            let cost = act(&root, &mut host, &person, id, case);
            control.push((cost.steps, cost.control_bytes));
            if id.is_power_of_two() {
                let started = Instant::now();
                FileOversight::read_publication(root.store(), &selected).unwrap();
                let read = started.elapsed();
                let written = one_write(&root, cost.history_bytes);
                println!(
                    "{{\"schema\":\"fa.gate-growth/1\",\"case\":\"{}\",\"action\":{id},\"steps\":{},\"control_bytes\":{},\"history_bytes\":{},\"microseconds\":{},\"read_all_microseconds\":{},\"write_all_microseconds\":{}}}",
                    case.name,
                    cost.steps,
                    cost.control_bytes,
                    cost.history_bytes,
                    cost.time.as_micros(),
                    read.as_micros(),
                    written.as_micros(),
                );
            }
        }
        // The run really did all of it, and nothing was left open or charged twice.
        let state = host.inspect();
        assert_eq!(state.executions, ACTIONS);
        assert_eq!(state.control.ledger.charged, selected.delivery.total);
        let stages = &state.control.ledger.stages;
        assert_eq!(stages.len() as u64, ACTIONS);
        assert!(
            stages
                .values()
                .all(|stage| *stage == ActionState::Confirmed)
        );
    }
    let first = control[0];
    assert!(
        control.iter().all(|cost| *cost == first),
        "the same for every action: {control:?}"
    );
    assert!(first.1 <= MOST_CONTROL_BYTES, "{first:?}");
    // The number that `registry/slo.json`, the README and the guide to the store name.
    assert_eq!(first.1, 1_261);
}
