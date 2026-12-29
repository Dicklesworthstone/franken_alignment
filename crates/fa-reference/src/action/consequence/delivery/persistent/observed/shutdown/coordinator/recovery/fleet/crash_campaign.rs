//! Random crashes, repeated commands and old leaders while a fleet is being stopped.
//!
//! Every journal, approval and effect is a real one. After each step the claims of both
//! leaders are compared with the journals of the domains, read again from disk. It all
//! runs in one process: a crash is an owner that is dropped after a chosen write has
//! failed, or between two writes. No power failure and no network is part of it.
use super::super::test_support::{BARRIERS, Directory, JournalIo};
use super::*;
use crate::action::consequence::delivery::StopReceipt;

#[allow(dead_code)]
#[path = "../../../recovery/fixture.rs"]
mod effect_fixture;
use effect_fixture::Ready;

const SEEDS: u64 = 24;
const STEPS: usize = 30;
const DOMAINS: u64 = 4;
/// The commands of the old and the new leader.
const OPERATIONS: [u64; 2] = [899, 900];
const NEW: usize = 1;
const UNITS: u64 = 16;

/// SplitMix64, so that a seed always gives the same run.
struct Random(u64);
impl Random {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (mixed ^ (mixed >> 31)) % bound
    }
}

/// Where a leader dies during its visit to a domain.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// While it writes down what it is about to do.
    Intent(JournalIo),
    /// After that, before it touches the domain.
    Entered,
    /// While the journal of the domain is replaced.
    Domain(JournalIo),
    /// The domain has stopped, and nobody has been told.
    Stopped,
    /// While it writes down what it saw.
    Completion(JournalIo),
}
const PLACES: usize = 2 + 3 * BARRIERS.len();
fn place(number: usize) -> Place {
    match number % PLACES {
        0 => Place::Entered,
        1 => Place::Stopped,
        rest => {
            let barrier = BARRIERS[(rest - 2) % BARRIERS.len()];
            match (rest - 2) / BARRIERS.len() {
                0 => Place::Intent(barrier),
                1 => Place::Domain(barrier),
                _ => Place::Completion(barrier),
            }
        }
    }
}

/// What has become of the one approved effect of a domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Approved,
    Sent,
    Executed,
}

struct Domain {
    root: effect_fixture::Directory,
    profile: FileOversightProfile,
    owner: Option<Ready>,
    work: Work,
    /// The first stop that was found in its journal.
    stop: Option<StopReceipt>,
    /// Its journal when a leader first called it drained.
    drained: Option<Vec<u8>>,
}

struct Leader {
    root: Directory,
    plan: FileShutdownPlan,
    operation: u64,
    running: Option<FileShutdownCoordinator>,
    /// The last revision that it knows to be stored. The operator keeps it elsewhere.
    floor: u64,
    backup: Option<(u64, Vec<u8>)>,
}

/// What has happened over all seeds, so that a run in which nothing happens fails.
#[derive(Debug, Default)]
struct Seen {
    crashes: usize,
    domain_writes_cut: usize,
    sent_before_the_stop: usize,
    refused_after_the_stop: usize,
    kept_out_by_the_fence: usize,
    stopped_without_a_leader: usize,
    old_images: usize,
    stopped_by: [usize; 2],
    outcomes_lost_for_good: usize,
}

impl Leader {
    fn open(&self, floor: u64) -> Result<FileShutdownCoordinator, JournalError> {
        FileShutdownCoordinator::open(self.root.store(), &self.plan, MAX_JOURNAL_BYTES, floor)
    }
    fn start(&mut self) {
        let coordinator = self.open(self.floor).unwrap();
        let session = coordinator.report().current_session;
        assert!(session.domains.iter().all(|shown| !shown.latest_succeeded));
        self.floor = coordinator.revision();
        self.running = Some(coordinator);
    }
    fn die(&mut self) {
        if let Some(coordinator) = self.running.take() {
            self.floor = coordinator.revision();
        }
    }
    /// Keep a copy of its journal, or put the kept one back.
    fn back_up_or_restore(&mut self, seen: &mut Seen) {
        let journal = self.root.store().join(storage::CANONICAL);
        let Some((revision, image)) = self.backup.take() else {
            let revision = self.running.as_ref().unwrap().revision();
            self.backup = Some((revision, std::fs::read(journal).unwrap()));
            return;
        };
        self.die();
        std::fs::write(journal, image).unwrap();
        if revision < self.floor {
            // The number that is kept elsewhere gives the old journal away.
            assert_eq!(self.open(self.floor).unwrap_err(), Error::Stale.into());
            seen.old_images += 1;
        }
        // Somebody who has lost that number starts the old leader all the same.
        self.floor = revision;
        self.start();
    }
}

/// Returns whether the journal of the domain was being replaced at that moment.
fn die_during_visit(
    coordinator: &mut FileShutdownCoordinator,
    id: u64,
    at: ElapsedTick,
    place: Place,
) -> bool {
    let kind = ShutdownVisitKind::RecoverStopped { at };
    if let Place::Intent(barrier) = place {
        coordinator.store.fail_once(barrier);
        coordinator
            .recover_and_drain(coordinator.revision(), id, at)
            .unwrap_err();
        return false;
    }
    let (index, attempt) = coordinator
        .begin_registered_terminal(coordinator.revision(), id, kind)
        .unwrap();
    if matches!(place, Place::Entered) {
        return false;
    }
    let directory = coordinator.campaign.plan.domains[index].directory.clone();
    let result = storage::Store::open(&directory).and_then(|store| {
        if let Place::Domain(barrier) = place {
            store.fail_once(barrier);
        }
        coordinator.recover_locked(index, attempt, at, store)
    });
    let cut = matches!(&result, Err(JournalError::Io(_)));
    if let Place::Completion(barrier) = place {
        coordinator.store.fail_once(barrier);
        coordinator.finish(index, attempt, result).unwrap_err();
    }
    cut
}

struct World {
    random: Random,
    at: u64,
    /// The endpoint has forgotten what was sent. Nobody can learn its outcome any more,
    /// also if it was executed: that is settled only when somebody asks the endpoint.
    late: bool,
    domains: Vec<Domain>,
    leaders: [Leader; 2],
}

impl World {
    fn new(seed: u64) -> Self {
        let mut random = Random(seed);
        let late = random.below(4) == 0;
        let domains: Vec<_> = (1..=DOMAINS)
            .map(|id| {
                let mut profile = effect_fixture::profile();
                profile.delivery.scope.run = id;
                profile.delivery.scope.authority = 100 + id;
                let root = effect_fixture::Directory::new();
                Domain {
                    owner: Some(Ready::new(&root, profile.clone(), true)),
                    root,
                    profile,
                    work: Work::Approved,
                    stop: None,
                    drained: None,
                }
            })
            .collect();
        let leaders = OPERATIONS.map(|operation| {
            let registered = domains
                .iter()
                .map(|domain| {
                    let host = &domain.owner.as_ref().unwrap().host;
                    host.shutdown_domain(domain.profile.delivery.scope.run)
                        .unwrap()
                })
                .collect();
            let plan = FileShutdownPlan::new(
                operation,
                registered,
                MAX_SHUTDOWN_ATTEMPTS,
                MAX_SHUTDOWN_HEAD_BYTES,
            )
            .unwrap();
            let root = Directory::new();
            let coordinator =
                FileShutdownCoordinator::create(root.store(), &plan, MAX_JOURNAL_BYTES).unwrap();
            Leader {
                root,
                plan,
                operation,
                running: Some(coordinator),
                floor: 0,
                backup: None,
            }
        });
        Self {
            random,
            at: if late { 1000 } else { 1 },
            late,
            domains,
            leaders,
        }
    }

    fn step(&mut self, seen: &mut Seen) {
        self.at += 1;
        for leader in &mut self.leaders {
            if leader.running.is_none() {
                leader.start();
            }
        }
        let domain = self.random.below(DOMAINS) as usize;
        let leader = self.random.below(2) as usize;
        match self.random.below(14) {
            0..=3 => self.work(domain, seen),
            4 | 5 => self.domains[domain].owner = None,
            6 => self.stop_itself(domain, seen),
            7 | 8 => self.stop_a_running_one(leader, domain, seen),
            9 => self.leaders[leader].back_up_or_restore(seen),
            10 => {
                let _ = self.pass(leader, false);
            }
            choice => self.pass_and_die(leader, domain, choice == 11, seen),
        }
    }

    /// The owner goes on with its work. Once it is stopped, it sends nothing more.
    fn work(&mut self, number: usize, seen: &mut Seen) {
        let domain = &mut self.domains[number];
        let Some(owner) = &mut domain.owner else {
            return;
        };
        if owner.host.storage_failure().is_some() {
            domain.owner = None;
            return;
        }
        match domain.work {
            Work::Approved => {
                let sent = owner.try_dispatch();
                assert_eq!(sent.is_ok(), domain.stop.is_none(), "{sent:?}");
                if sent.is_ok() {
                    domain.work = Work::Sent;
                    seen.sent_before_the_stop += 1;
                } else {
                    seen.refused_after_the_stop += 1;
                }
            }
            // What was sent before the stop may arrive until the endpoint is fenced.
            Work::Sent => {
                let progress = owner.host.stop_progress();
                let fenced = progress.is_ok_and(|progress| progress.endpoint_fenced);
                if owner.host.publish(owner.host.revision(), 1).is_ok() {
                    assert!(!fenced, "an effect arrived behind the fence");
                    domain.work = Work::Executed;
                } else if fenced {
                    seen.kept_out_by_the_fence += 1;
                }
            }
            Work::Executed => {}
        }
    }

    /// The domain carries out the new command, and its acknowledgment is lost.
    fn stop_itself(&mut self, number: usize, seen: &mut Seen) {
        let domain = &mut self.domains[number];
        let Some(owner) = &mut domain.owner else {
            return;
        };
        if domain.stop.is_some() || owner.host.storage_failure().is_some() {
            return;
        }
        let request = effect_fixture::request(&owner.host);
        assert_eq!(request.operation, OPERATIONS[NEW]);
        owner
            .host
            .stop_and_drain(owner.host.revision(), request, ElapsedTick(self.at))
            .unwrap();
        seen.stopped_without_a_leader += 1;
    }

    /// A leader stops an owner that is still at work. One of the two may die of it.
    fn stop_a_running_one(&mut self, leader: usize, number: usize, seen: &mut Seen) {
        let leader = &mut self.leaders[leader];
        let coordinator = leader.running.as_mut().unwrap();
        let domain = &mut self.domains[number];
        let Some(owner) = &mut domain.owner else {
            return;
        };
        // The other leader's stop is refused before anything is written. A failure
        // that waits for a write would then hit the owner's own work much later.
        let writes = domain
            .stop
            .as_ref()
            .is_none_or(|stop| stop.request().operation == leader.operation);
        let fault = self.random.below(4);
        let barrier = BARRIERS[self.random.below(BARRIERS.len() as u64) as usize];
        match fault {
            0 => coordinator.store.fail_once(barrier),
            1 if writes => owner.host.store.fail_once(barrier),
            _ => {}
        }
        let visit = coordinator.advance(
            coordinator.revision(),
            number as u64 + 1,
            &mut owner.host,
            ElapsedTick(self.at),
        );
        match visit {
            Err(_) => leader.die(),
            Ok(Err(JournalError::Io(_))) => seen.domain_writes_cut += 1,
            Ok(_) => {}
        }
    }

    fn clocks(&self) -> Vec<FileShutdownClock> {
        (1..=DOMAINS)
            .map(|domain| FileShutdownClock {
                domain,
                clock_domain: 99,
                at: ElapsedTick(self.at),
            })
            .collect()
    }

    fn pass(&mut self, leader: usize, resume: bool) -> FileShutdownRecoveryPass {
        let clocks = self.clocks();
        let coordinator = self.leaders[leader].running.as_mut().unwrap();
        let revision = coordinator.revision();
        if resume {
            coordinator.resume_registered_pass(revision, &clocks)
        } else {
            coordinator.recover_registered_pass(revision, &clocks)
        }
        .unwrap()
    }

    fn pass_and_die(&mut self, leader: usize, number: usize, resume: bool, seen: &mut Seen) {
        // Die where something is left to do, if there is such a domain.
        let last = self
            .domains
            .iter()
            .position(|domain| domain.owner.is_none() && domain.drained.is_none())
            .unwrap_or(number) as u64
            + 1;
        let place = place(seen.crashes);
        seen.crashes += 1;
        let clocks = self.clocks();
        let at = ElapsedTick(self.at);
        let leader = &mut self.leaders[leader];
        let coordinator = leader.running.as_mut().unwrap();
        match place {
            Place::Intent(barrier) | Place::Completion(barrier) if resume => {
                coordinator.store.fail_once(barrier);
                let revision = coordinator.revision();
                let _ = coordinator
                    .resume_registered_pass(revision, &clocks)
                    .unwrap();
            }
            place => {
                for id in 1..last {
                    let _ = coordinator
                        .recover_and_drain(coordinator.revision(), id, at)
                        .unwrap();
                }
                if die_during_visit(coordinator, last, at, place) {
                    seen.domain_writes_cut += 1;
                }
            }
        }
        leader.die();
    }

    /// Everything that a leader claims or a journal says and that is not so.
    fn falsehoods(&mut self) -> Vec<String> {
        let mut found = Vec::new();
        let mut journals = Vec::new();
        for (domain, id) in self.domains.iter_mut().zip(1_u64..) {
            let journal =
                FileOversight::read_publication(domain.root.store(), &domain.profile).unwrap();
            let ledger = &journal.control.ledger;
            if ledger.available + ledger.reserved + ledger.charged != 100 {
                found.push(format!("domain {id} made or lost units"));
            }
            if journal.executions != u64::from(domain.work == Work::Executed) {
                found.push(format!(
                    "domain {id} did not execute what it was seen to do"
                ));
            }
            if domain.stop.is_none() {
                domain.stop.clone_from(&journal.stop);
            }
            if domain.stop != journal.stop {
                found.push(format!("domain {id} has another stop or none any more"));
            }
            let now = domain.root.bytes();
            if domain.drained.as_ref().is_some_and(|image| *image != now) {
                found.push(format!("domain {id} was drained and has changed"));
            }
            journals.push(journal);
        }
        for leader in &self.leaders {
            let Some(coordinator) = &leader.running else {
                continue;
            };
            let name = leader.operation;
            let stopped_by_it = |id: u64| {
                let stop = &journals[id as usize - 1].stop;
                stop.as_ref()
                    .is_some_and(|stop| stop.request().operation == name)
            };
            let report = coordinator.report();
            for visit in &report.visits {
                let seen = matches!(visit.result, ShutdownVisitResult::Observed { .. });
                if seen && !stopped_by_it(visit.domain) {
                    found.push(format!("{name} recorded a stop of {}", visit.domain));
                }
            }
            for shown in &report.current_session.domains {
                let observed = shown.last_observation.as_ref();
                let Some(claim) = observed
                    .filter(|_| shown.latest_succeeded && !report.unavailable)
                    .and_then(|observation| observation.stop.as_ref())
                else {
                    continue;
                };
                let id = shown.domain;
                if !stopped_by_it(id) {
                    found.push(format!("{name} says that {id} is stopped"));
                }
                if claim.drained() {
                    let journal = &journals[id as usize - 1];
                    let ledger = &journal.control.ledger;
                    if ledger.reserved != 0 || ledger.charged != UNITS * journal.executions {
                        found.push(format!("{name} says that {id} is drained"));
                    }
                    let domain = &mut self.domains[id as usize - 1];
                    if domain.drained.is_none() {
                        domain.drained = Some(domain.root.bytes());
                    }
                }
            }
        }
        found
    }

    /// Nobody interferes any more. Both leaders have to arrive at the truth.
    fn finish(mut self, seen: &mut Seen) {
        self.at += 1;
        for domain in &mut self.domains {
            domain.owner = None;
        }
        let first = self.random.below(2) as usize;
        for (leader, resume) in [
            (first, false),
            (1 - first, false),
            (first, true),
            (1 - first, true),
        ] {
            if self.leaders[leader].running.is_none() {
                self.leaders[leader].start();
            }
            let pass = self.pass(leader, resume);
            assert_eq!(self.falsehoods(), Vec::<String>::new());
            for (member, domain) in pass.members().iter().zip(&self.domains) {
                let by = domain.stop.as_ref().unwrap().request().operation;
                let lost = self.late && domain.work != Work::Approved;
                match &member.result {
                    FileShutdownPassResult::Observed(observation) => {
                        assert_eq!(by, OPERATIONS[leader]);
                        let drained = observation.stop.as_ref().unwrap().drained();
                        assert_eq!(drained, !lost, "{:?}, late: {}", domain.work, self.late);
                    }
                    FileShutdownPassResult::Refused(_) => assert_ne!(by, OPERATIONS[leader]),
                    other => panic!("nothing was in the way: {other:?}"),
                }
            }
        }
        for domain in &self.domains {
            let by = domain.stop.as_ref().unwrap().request().operation;
            let journal =
                FileOversight::read_publication(domain.root.store(), &domain.profile).unwrap();
            let lost = self.late && domain.work != Work::Approved;
            let charged = lost || domain.work == Work::Executed;
            // An effect whose outcome is lost stays charged. All others are settled.
            assert_eq!(
                journal.control.ledger.charged,
                if charged { UNITS } else { 0 }
            );
            assert_eq!(journal.control.ledger.reserved, 0);
            seen.outcomes_lost_for_good += usize::from(lost);
            seen.stopped_by[usize::from(by == OPERATIONS[NEW])] += 1;
        }
    }
}

#[test]
fn crashes_and_old_leaders_never_lead_to_a_false_stop_or_a_second_charge() {
    let mut seen = Seen::default();
    for seed in 1..=SEEDS {
        let mut world = World::new(seed);
        for step in 0..STEPS {
            world.step(&mut seen);
            assert_eq!(
                world.falsehoods(),
                Vec::<String>::new(),
                "seed {seed}, step {step}"
            );
        }
        world.finish(&mut seen);
    }
    println!("seeds 1 to {SEEDS}, {STEPS} steps each: {seen:?}");
    assert!(seen.crashes >= 3 * PLACES);
    assert!(seen.domain_writes_cut > 0);
    assert!(seen.sent_before_the_stop > 0);
    assert!(seen.refused_after_the_stop > 0);
    assert!(seen.kept_out_by_the_fence > 0);
    assert!(seen.stopped_without_a_leader > 0);
    assert!(seen.old_images > 0);
    assert!(seen.stopped_by.iter().all(|count| *count > 0));
    assert!(seen.outcomes_lost_for_good > 0);
}

/// The comparison itself has to notice a stop that is no longer there.
#[test]
fn a_stop_that_disappears_from_a_domain_is_noticed() {
    let mut world = World::new(1);
    let running = world.domains[0].root.bytes();
    for domain in &mut world.domains {
        domain.owner = None;
    }
    world.at += 1;
    let pass = world.pass(NEW, false);
    assert!(pass.all_observed_stopped());
    assert_eq!(world.falsehoods(), Vec::<String>::new());
    let journal = world.domains[0].root.store().join(storage::CANONICAL);
    std::fs::write(journal, running).unwrap();
    let found = world.falsehoods();
    assert!(found.contains(&"900 says that 1 is stopped".to_owned()));
    assert!(found.contains(&"domain 1 has another stop or none any more".to_owned()));
}
