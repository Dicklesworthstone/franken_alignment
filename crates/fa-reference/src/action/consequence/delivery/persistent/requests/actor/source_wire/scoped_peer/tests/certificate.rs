//! After a policy change, new work needs a fresh topology certificate.
//! Real sockets, topology files, evidence and the original locked journal.
use super::sequences::{cancelled, exchange};
use super::*;
use crate::action::consequence::delivery::persistent::governance::PolicyUpdate;
use crate::action::consequence::delivery::persistent::observed::driver::topology::{
    DriverTopologyOutcome, FileDriverTopology,
};
use crate::action::consequence::delivery::persistent::observed::mediation::source::{
    TOPOLOGY_REFRESH_READ_BYTES, TopologySourceRefusal,
};
use crate::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use crate::action::consequence::mediation::MAX_CHECK_EDGE_VISITS;
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;

const INVENTORY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

/// The bypass is one more edge, straight from the actor to the sink.
fn graph(checks: u64, bypass: bool) -> String {
    let bypass = if bypass {
        r#",{"id":3,"from":1,"to":4,"channel":"dispatch","route":"publication","provenance":103}"#
    } else {
        ""
    };
    format!(
        r#"{{"schema":"fa.authority-topology/1","generation":1,"inventory_generation":1,
        "complete_inventory_generation":1,
        "scope":{{"tenant":1,"principal":2,"run":3,"branch":4,"authority":5,"purpose":"effect"}},
        "target":{{"adapter":10,"object":11,"contract_version":1,"expected_version":1,"generation":1}},
        "inventory_scope":{{"tenant":1,"principal":2,"purpose":1}},"family":"file-publication",
        "nodes":[{{"id":1,"kind":"actor"}},{{"id":2,"kind":"enforcer"}},{{"id":4,"kind":"sink"}}],
        "edges":[{{"id":1,"from":1,"to":2,"channel":"dispatch","route":"publication","provenance":101}},
        {{"id":2,"from":2,"to":4,"channel":"dispatch","route":"publication","provenance":102}}{bypass}],
        "enforcers":[{{"node":2,"adapter":10,"contract_version":1,"generation":1,"provenance":102}}],
        "gates":[2],"check_edge_budget":{MAX_CHECK_EDGE_VISITS},
        "source_limits":{{"checks":{checks},"read_bytes":{}}}}}"#,
        checks * TOPOLOGY_REFRESH_READ_BYTES
    )
}

/// One settled request 7 under policy 1, then policy 2. The driver keeps the
/// topology it was started with and has spent exactly one source check.
fn after_promotion(checks: u64, calls: &Cell<usize>) -> Fixture {
    let mut f = Fixture::new();
    let (topology, inventory) = (f.root.join("topology.json"), f.root.join("inventory.json"));
    std::fs::write(&topology, graph(checks, false)).unwrap();
    std::fs::write(&inventory, INVENTORY).unwrap();
    let expected = LoadedAuthorityTopology::from_json_bytes(
        graph(checks, false).as_bytes(),
        INVENTORY.as_bytes(),
    )
    .unwrap();
    let source = {
        let mut host = f.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(1)).unwrap();
        let revision = host.revision();
        let observer = host
            .enable_mediation(revision, expected.graph().clone())
            .unwrap();
        let revision = host.revision();
        observer
            .bind_topology_source(&host, revision, topology, inventory, expected)
            .unwrap()
    };
    let revision = f.driver.supervisor().host().unwrap().revision();
    f.driver
        .require_topology(revision, FileDriverTopology::new(source))
        .unwrap();
    let first = f.driver.refresh_topology(revision).unwrap();
    assert!(first.refusal.is_none());
    cancelled(&mut f, 7, &[], calls);
    assert_eq!(
        spent(&f),
        1,
        "a standing certificate admits without a check"
    );
    let (revision, state) = {
        let host = f.driver.supervisor().host().unwrap();
        (host.revision(), host.inspect())
    };
    let update = PolicyUpdate::new(
        1,
        state.control.sequence,
        state.control.ledger.epoch,
        Policy::new(
            2,
            vec![Predicate::ExactValue {
                key: 7,
                value: b"ok".to_vec(),
            }],
        )
        .unwrap(),
    )
    .unwrap();
    f.driver.replace_policy(revision, &update).unwrap();
    {
        let host = f.driver.supervisor().host().unwrap();
        let current = host.mediation_snapshot().unwrap();
        assert!(current.available && current.accepted.is_none());
        assert_eq!(host.inspect().control.ledger.epoch, 1);
    }
    assert_eq!(spent(&f), 1, "the promotion itself reads no topology");
    f
}

fn spent(f: &Fixture) -> u64 {
    f.driver.topology().unwrap().source().work().checks
}

fn next(f: &Fixture) -> Command {
    let Command::Submit {
        request,
        mut proposal,
    } = f.submit(8, b"next")
    else {
        unreachable!("the fixture submits");
    };
    proposal.expected_policy_epoch = 1;
    Command::Submit { request, proposal }
}

fn send(f: &mut Fixture, command: &Command) {
    let mut bytes = encode_command(command).unwrap();
    bytes.push(b'\n');
    f.actor.write_all(&bytes).unwrap();
}

#[test]
fn a_policy_change_costs_one_check_at_the_next_new_request_and_none_elsewhere() {
    let calls = Cell::new(0);
    let mut f = after_promotion(2, &calls);
    // With both sources gone, history is still answered and nothing is read.
    let inventory = f.root.join("inventory.json");
    let evidence = f.root.join("evidence.json");
    let kept = std::fs::read(&evidence).unwrap();
    std::fs::remove_file(&inventory).unwrap();
    std::fs::remove_file(&evidence).unwrap();
    let before = f.driver.supervisor().host().unwrap().inspect();
    let count = calls.get();
    let old = f.submit(7, b"same-owner");
    for command in [old, Command::Poll { request: 7 }] {
        assert!(matches!(
            exchange(&mut f, command, 8, &[7], true, &calls).result,
            Ok(Knowledge::Known {
                value: ActorOutcome::CancelledBeforeDispatch,
                ..
            })
        ));
    }
    assert_eq!(f.driver.supervisor().host().unwrap().inspect(), before);
    assert_eq!((spent(&f), calls.get()), (1, count));

    std::fs::write(&inventory, INVENTORY).unwrap();
    std::fs::write(&evidence, kept).unwrap();
    // The new request pays for exactly one check; its own retry pays nothing.
    for _ in 0..2 {
        let command = next(&f);
        assert!(matches!(
            exchange(&mut f, command, 8, &[7], true, &calls).result,
            Ok(Knowledge::Pending { .. })
        ));
        assert_eq!(spent(&f), 2);
    }
    let host = f.driver.supervisor().host().unwrap();
    assert!(host.mediation_snapshot().unwrap().accepted.is_some());
    assert!(matches!(
        host.request_status(8).unwrap().disposition,
        FileRequestDisposition::Admitted { .. }
    ));
    assert_eq!(host.inspect().control.ledger.epoch, 1);
}

#[test]
fn a_lost_a_changed_and_an_unpaid_topology_each_admit_nothing_and_end_the_turn() {
    for fault in ["lost inventory", "new bypass", "no allowance left"] {
        let calls = Cell::new(0);
        let checks = if fault == "no allowance left" { 1 } else { 2 };
        let mut f = after_promotion(checks, &calls);
        match fault {
            "lost inventory" => std::fs::remove_file(f.root.join("inventory.json")).unwrap(),
            "new bypass" => std::fs::write(f.root.join("topology.json"), graph(2, true)).unwrap(),
            _ => {}
        }
        let count = calls.get();
        let command = next(&f);
        send(&mut f, &command);
        let started = Instant::now();
        let error = loop {
            assert!(started.elapsed() < Duration::from_secs(2), "{fault}");
            if let Err(error) = f.driver.drive_peer_sequence_from_file(
                &mut f.session,
                8,
                &[7],
                &mut f.source,
                || {
                    calls.set(calls.get() + 1);
                    ElapsedTick(1)
                },
                DriveBudget::default(),
            ) {
                break error;
            }
        };
        assert!(
            matches!(error, FileActorPeerDriveError::Topology(_)),
            "{fault}: {error:?}"
        );
        assert_eq!(calls.get(), count, "{fault}: evidence was not reached");
        let last = f.driver.topology().unwrap().last_observation().unwrap();
        let DriverTopologyOutcome::Finished(Ok(report)) = &last.outcome else {
            panic!("{fault}: {last:?}");
        };
        assert!(
            match fault {
                "lost inventory" => matches!(report.refusal, Some(TopologySourceRefusal::Input(_))),
                "new bypass" => report.refusal == Some(TopologySourceRefusal::ChangedInput),
                _ => report.refusal == Some(TopologySourceRefusal::BudgetExhausted),
            },
            "{fault}: {report:?}"
        );
        {
            let host = f.driver.supervisor().host().unwrap();
            assert_eq!(
                host.request_status(8),
                Err(JournalError::Contract(Error::Missing)),
                "{fault}"
            );
            assert!(!host.mediation_snapshot().unwrap().available, "{fault}");
            let state = host.inspect();
            assert_eq!((state.executions, state.control.ledger.charged), (0, 0));
        }
        // The actor learns only that this was unavailable.
        let mut response = Vec::new();
        while response.last() != Some(&b'\n') {
            assert!(started.elapsed() < Duration::from_secs(2), "{fault}");
            f.driver
                .drive_peer_sequence_observe(&mut f.session, 8, &[7], DriveBudget::default())
                .unwrap();
            let mut buffer = [0; 4096];
            match f.actor.read(&mut buffer) {
                Ok(0) => panic!("unexpected peer EOF"),
                Ok(n) => response.extend_from_slice(&buffer[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::yield_now(),
                Err(e) => panic!("{e}"),
            }
        }
        assert_eq!(
            decode_response(&response[..response.len() - 1])
                .unwrap()
                .result,
            Err(WireError::Unavailable),
            "{fault}"
        );
    }
}

#[test]
fn an_intake_without_the_driver_reads_no_topology_and_records_the_refusal() {
    let calls = Cell::new(0);
    let mut f = after_promotion(2, &calls);
    let command = next(&f);
    send(&mut f, &command);
    let started = Instant::now();
    while f.driver.supervisor().host().unwrap().request_status(8)
        == Err(JournalError::Contract(Error::Missing))
    {
        assert!(started.elapsed() < Duration::from_secs(2));
        f.driver
            .supervisor_mut()
            .drive_peer_sequence_from_file(
                &mut f.session,
                8,
                &[7],
                &mut f.source,
                || ElapsedTick(1),
                DriveBudget::default(),
            )
            .unwrap();
    }
    assert_eq!(spent(&f), 1);
    let host = f.driver.supervisor().host().unwrap();
    assert_eq!(
        host.request_status(8).unwrap().disposition,
        FileRequestDisposition::NotAdmitted(Error::Incomplete)
    );
}
