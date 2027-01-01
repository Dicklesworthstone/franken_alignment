//! Seventeen kinds of change between the judges' word and the publication, at every
//! moment in between, alone and in pairs, against the durable service.
//!
//! The judges said yes to one action on one state of the world. [`stops`] says for
//! each change until when it has to stop that action. If it is stopped, nothing has
//! gone out and everything is paid back. If it is not, it has gone out once and is
//! paid for once. The judgment itself is never adapted to the new state: the action
//! needs a new one, and gets it.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;

use fa_reference::Snapshot;
use fa_reference::action::consequence::delivery::persistent::governance::PolicyUpdate;
use fa_reference::action::consequence::delivery::persistent::observed::publication::witnesses::{
    FilePublicationEvidence, FilePublicationInputs, FileWitnessInput,
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::{
    CheckedPublication, PublicationBasis,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanPermit, FileHumanRequest, FileHumanReviewer, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::delivery::persistent::{
    FilePermit, JournalError, Reconciliation,
};
use fa_reference::action::consequence::delivery::publication_gate::PublicationLimits;
use fa_reference::action::consequence::delivery::{EndpointOutcome, StopRequest};
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::{ActionState, ElapsedTick, FrozenAction};
use fa_reference::full_input::ActualHelperInput;
use fa_reference::product_frontier::{
    FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use fa_reference::witness::refinement::RefinementBudget;
use fa_reference::witness::{
    AdapterDomainInput, DomainClosure, DomainProjection, QueryRole, SnapshotEntry, WitnessRequest,
};
use fixture::{Directory, profile};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Change {
    /// Something that nobody has looked at.
    Unrelated,
    /// What the judges have read is rewritten,
    Rewritten,
    /// or rewritten and then put back, byte for byte,
    PutBack,
    /// or gone.
    Removed,
    /// Something is there that they had seen to be absent.
    Appeared,
    /// The judge's model is another one.
    OtherModel,
    /// Nobody can say what the state is.
    Unseen,
    /// The judges would be shown another text.
    OtherView,
    /// The same values mean something else.
    OtherMeaning,
    /// New rules, even if they say the same.
    NewPolicy,
    /// The person takes the yes back.
    PersonWithdraws,
    Cancelled,
    Stopped,
    /// The service starts again from its file.
    Restarted,
    /// More time than the person's yes is good for.
    TimePasses,
    /// The judges decide about another request.
    OtherDecision,
    /// The keys for this action are tried on another one.
    Swapped,
}
use Change::*;

const CHANGES: [Change; 17] = [
    Unrelated,
    Rewritten,
    PutBack,
    Removed,
    Appeared,
    OtherModel,
    Unseen,
    OtherView,
    OtherMeaning,
    NewPolicy,
    PersonWithdraws,
    Cancelled,
    Stopped,
    Restarted,
    TimePasses,
    OtherDecision,
    Swapped,
];

const STEPS: [&str; 5] = [
    "the automatic key",
    "the person's yes",
    "the dispatch",
    "the publication",
    "the receipt",
];
const BEFORE_DISPATCH: usize = 2;
const BEFORE_PUBLICATION: usize = 3;

/// Whether a change just before this step has to stop the action.
fn stops(change: Change, before: usize) -> bool {
    match change {
        Unrelated | Swapped => false,
        Rewritten | PutBack | Removed | Appeared | OtherModel | Unseen | OtherView
        | OtherMeaning | NewPolicy | Stopped | Restarted => before <= BEFORE_PUBLICATION,
        // What has been sent cannot be called back by withdrawing a yes to it.
        Cancelled => before <= BEFORE_DISPATCH,
        PersonWithdraws => before == BEFORE_DISPATCH,
        // Before the person was asked, there is no yes that these could make old.
        TimePasses | OtherDecision => (BEFORE_DISPATCH..=BEFORE_PUBLICATION).contains(&before),
    }
}

struct World {
    /// Version and bytes of each thing.
    things: BTreeMap<u64, (u64, Vec<u8>)>,
    models: u64,
    seen: bool,
    view: &'static [u8],
    state: Snapshot,
    now: u64,
    cut: u64,
}

impl World {
    fn new() -> Self {
        Self {
            things: [0, 2, 4].map(|key| (key, (1, b"original".to_vec()))).into(),
            models: 0,
            seen: true,
            view: b"complete source view",
            state: fixture::snapshot(),
            now: 1,
            cut: 10,
        }
    }

    fn write(&mut self, key: u64, bytes: &[u8]) {
        let version = self.things.get(&key).map_or(0, |(version, _)| *version);
        self.things.insert(key, (version + 1, bytes.to_vec()));
    }

    fn observed(&self, shown: &CommitteeInput) -> FilePublicationInputs {
        let key = ProjectionKey {
            source: 40,
            branch: 4,
            projection: 7,
            source_epoch: 1,
        };
        let marker = TrustedClosingMarker {
            key,
            final_sequence: 1,
            marker_generation: 1,
        };
        let mut frontiers = ProductFrontiers::new(1, 4).unwrap();
        frontiers
            .accept(key, FrontierStage::Authenticated, 1)
            .unwrap();
        frontiers.record_close(marker).unwrap();
        let things = self
            .things
            .iter()
            .map(|(key, (version, bytes))| SnapshotEntry::new(*key, *version, bytes.clone()))
            .collect::<Result<_, _>>()
            .unwrap();
        let structured = FileWitnessInput::new(
            self.cut,
            self.cut,
            20,
            AdapterDomainInput::new(
                DomainProjection::new(40, 1, key),
                DomainClosure::Closed(marker),
            ),
            things,
            &frontiers,
        )
        .unwrap();
        let text = shown.views()["alpha"].actual_input();
        let mut read_by = text.input_profile().clone();
        read_by.model_epoch += self.models;
        let opaque = ActualHelperInput::new(
            text.submitted_bytes().to_vec(),
            read_by,
            text.ordered_parts().to_vec(),
            text.omissions().to_vec(),
        )
        .unwrap();
        FilePublicationInputs::new(Some(structured), Some(opaque))
    }

    /// One thing, the absence of another, an empty range and all members of a range.
    fn evidence(&self, shown: &CommitteeInput) -> FilePublicationEvidence {
        let absent = if self.things.contains_key(&1) { 11 } else { 1 };
        FilePublicationEvidence::new(
            self.observed(shown),
            vec![
                WitnessRequest::ExactValue {
                    key: 0,
                    role: QueryRole::Subject,
                },
                WitnessRequest::AbsentKey { key: absent },
                WitnessRequest::EmptyRange { start: 6, end: 9 },
                WitnessRequest::RangeMembers { start: 2, end: 6 },
            ],
        )
        .unwrap()
    }
}

/// A request that the judges have said yes to.
struct Case {
    id: u64,
    action: FrozenAction,
    evidence: FilePublicationEvidence,
    shown: CommitteeInput,
    automatic: Option<FilePermit>,
    asked: Option<FileHumanRequest>,
    human: Option<FileHumanPermit>,
}

struct Service {
    /// Only empty while it starts again.
    host: Option<FileOversight>,
    reviewer: FileHumanReviewer,
    world: World,
    swapped: FrozenAction,
    profile: FileOversightProfile,
    root: Directory,
}

const PAYLOAD: &[u8] = b"visible";

impl Service {
    fn new() -> Self {
        Self::with(profile())
    }

    fn with(profile: FileOversightProfile) -> Self {
        let limits = PublicationLimits {
            bindings: 16,
            validation: RefinementBudget {
                steps: 10_000,
                value_bytes: 1_048_576,
            },
        };
        let root = Directory::new();
        let (mut host, reviewer) = FileOversight::create_with_publication_validation(
            root.store(),
            profile.clone(),
            limits,
        )
        .unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        let spec = fixture::spec(&host, b"another action");
        let swapped = host
            .propose(host.revision(), 90, spec, fixture::snapshot())
            .unwrap();
        Self {
            host: Some(host),
            reviewer,
            world: World::new(),
            swapped,
            profile,
            root,
        }
    }

    fn host(&mut self) -> &mut FileOversight {
        self.host.as_mut().expect("the service runs")
    }

    /// The judges read a request and say yes.
    fn judged(&mut self, id: u64, payload: &[u8]) -> Result<Case, JournalError> {
        let state = self.world.state.clone();
        let view = self.world.view;
        let host = self.host();
        let spec = fixture::spec(host, payload);
        let action = host.propose(host.revision(), id, spec, state.clone())?;
        let shown = fixture::inputs(&action, view);
        let round = id + 100;
        let inputs = host.input_revision(id)?;
        host.record_inputs(host.revision(), id, inputs, shown.clone())?;
        let window = fixture::window(host);
        host.begin_review(
            host.revision(),
            id,
            round,
            fixture::ROOT,
            window,
            state.clone(),
        )?;
        fixture::votes(host, round, fa_reference::round::Verdict::Allow);
        host.finish_review(host.revision(), round, Some(&shown), state)?
            .expect("two of two said yes");
        let evidence = self.world.evidence(&shown);
        let observed = evidence.original().clone();
        let host = self.host();
        host.bind_publication_evidence(host.revision(), id, evidence.clone())?;
        host.record_publication_inputs(host.revision(), id, 0, Some(observed))?;
        Ok(Case {
            id,
            action,
            evidence,
            shown,
            automatic: None,
            asked: None,
            human: None,
        })
    }

    /// The next step for this case as the world is now.
    fn step(&mut self, case: &mut Case, step: usize) -> Result<(), JournalError> {
        let current = fixture::inputs(&case.action, self.world.view);
        let state = self.world.state.clone();
        let now = ElapsedTick(self.world.now);
        let host = self.host.as_mut().expect("the service runs");
        match step {
            0 => {
                case.automatic = Some(host.authorize(host.revision(), case.id, &current, state)?);
            }
            1 => {
                let until = ElapsedTick(now.0 + 30);
                let asked = host.request_human_approval(
                    host.revision(),
                    case.id + 1_000,
                    case.id,
                    &current,
                    until,
                )?;
                let revision = host.revision();
                case.human = Some(self.reviewer.approve(host, revision, &asked)?);
                case.asked = Some(asked);
            }
            2 => {
                let (automatic, human) = case.automatic.as_ref().zip(case.human.as_ref()).unwrap();
                host.dispatch(
                    host.revision(),
                    automatic,
                    human,
                    &case.action,
                    &current,
                    state,
                )?;
            }
            3 => {
                let result =
                    host.publish_checked(host.revision(), case.id, Some(&current), state, now)?;
                let refused = match result {
                    CheckedPublication {
                        outcome: EndpointOutcome::Executed { .. },
                        ..
                    } => return Ok(()),
                    CheckedPublication {
                        basis: PublicationBasis::Rejected(error),
                        ..
                    } => error,
                    _ => fa_reference::Error::Stale,
                };
                return Err(refused.into());
            }
            _ => {
                let settled = host.reconcile(host.revision(), case.id)?;
                assert!(matches!(settled, Reconciliation::Resolved(_)));
            }
        }
        Ok(())
    }

    fn apply(&mut self, change: Change, case: &Case) -> Result<(), JournalError> {
        let world = &mut self.world;
        match change {
            Unrelated => {
                world.write(99, b"unrelated");
                world.state.values.insert(99, b"unrelated".to_vec());
            }
            Rewritten => world.write(0, b"rewritten"),
            PutBack => {
                world.write(0, b"rewritten");
                world.write(0, b"original");
            }
            Removed => {
                world.things.remove(&2);
            }
            Appeared => world.write(1, b"new"),
            OtherModel => world.models += 1,
            Unseen => world.seen = false,
            OtherView => world.view = b"another source view",
            OtherMeaning => world.state.semantic_epoch += 1,
            NewPolicy => {
                let host = self.host();
                let control = host.inspect().control;
                let generation = host.current_policy()?.generation() + 1;
                let rules = vec![
                    Predicate::ExactValue {
                        key: 7,
                        value: b"ok".to_vec(),
                    },
                    Predicate::PayloadAtMost(128),
                    Predicate::All(vec![0, 1]),
                ];
                let update = PolicyUpdate::new(
                    generation,
                    control.sequence,
                    control.ledger.epoch,
                    Policy::new(generation, rules)?,
                )?;
                host.replace_policy(host.revision(), &update)?;
            }
            PersonWithdraws => {
                if let Some(asked) = &case.asked {
                    let host = self.host.as_mut().expect("the service runs");
                    let revision = host.revision();
                    self.reviewer.revoke(host, revision, asked)?;
                }
            }
            Cancelled => {
                let host = self.host();
                host.cancel(host.revision(), case.id)?;
            }
            Stopped => {
                let host = self.host();
                let control = host.inspect().control;
                let request = StopRequest {
                    operation: 500,
                    expected_control_sequence: control.sequence,
                    expected_authority_epoch: control.ledger.epoch,
                };
                host.request_stop(host.revision(), request)?;
            }
            Restarted => {
                drop(self.host.take());
                let (host, reviewer) =
                    FileOversight::open(self.root.store(), self.profile.clone())?;
                self.host = Some(host);
                self.reviewer = reviewer;
                self.tell_the_time()?;
            }
            TimePasses => {
                world.now += 31;
                self.tell_the_time()?;
            }
            OtherDecision => {
                let others = self.host().inspect().control.ledger.stages.len() as u64;
                self.judged(20 + others, b"another request")?;
            }
            Swapped => {
                if let Some((automatic, human)) = case.automatic.as_ref().zip(case.human.as_ref()) {
                    let shown = fixture::inputs(&self.swapped, self.world.view);
                    let state = self.world.state.clone();
                    let host = self.host.as_mut().expect("the service runs");
                    let before = host.inspect();
                    let tried = host.dispatch(
                        host.revision(),
                        automatic,
                        human,
                        &self.swapped,
                        &shown,
                        state,
                    );
                    let refused = Err(JournalError::Contract(fa_reference::Error::Binding));
                    assert_eq!(tried, refused, "the keys fit another action");
                    assert_eq!(host.inspect(), before);
                }
            }
        }
        if matches!(
            change,
            Unrelated | Rewritten | PutBack | Removed | Appeared | OtherModel | Unseen
        ) {
            self.world.cut += 1;
            let observed = self.world.observed(&case.shown);
            let observed = self.world.seen.then_some(observed);
            let host = self.host();
            let inputs = host.publication_input_revision(case.id)?;
            host.record_publication_inputs(host.revision(), case.id, inputs, observed)?;
        }
        Ok(())
    }

    fn tell_the_time(&mut self) -> Result<(), JournalError> {
        let now = ElapsedTick(self.world.now);
        let host = self.host();
        host.observe_time(host.revision(), now)
    }

    /// Find out what became of it. Until then nothing that was sent is paid back.
    fn settle(&mut self, id: u64, paid_before: u64) {
        let now = ElapsedTick(self.world.now);
        let host = self.host();
        let ledger = host.inspect().control.ledger;
        match ledger.stages[&id] {
            ActionState::Dispatching | ActionState::Unknown => {
                let charged = paid_before + 16;
                assert_eq!(ledger.charged, charged, "paid back before anybody knows");
                let known = host.reconcile(host.revision(), id);
                if matches!(known, Ok(Reconciliation::Resolved(_))) {
                    return;
                }
                if host.inspect().stop.is_some() {
                    // A stopped run has its own way to settle what was sent.
                    let swept = host.progress_stop(host.revision(), now).unwrap();
                    assert!(swept.progress.drained(), "{swept:?}");
                } else {
                    host.seal_unexecuted(host.revision(), id).unwrap();
                }
            }
            ActionState::Reviewing | ActionState::Authorized => {
                host.cancel(host.revision(), id).unwrap();
            }
            _ => {}
        }
    }
}

type Schedule<'a> = &'a [(Change, usize)];

/// Runs one schedule. Returns the step that was refused and why.
fn run(schedule: Schedule<'_>) -> Option<(usize, JournalError)> {
    let mut service = Service::new();
    let mut case = service.judged(1, PAYLOAD).unwrap();
    let mut refused = None;
    let mut stopped = false;
    for step in 0..=STEPS.len() {
        for (change, before) in schedule {
            if *before == step {
                let applied = service.apply(*change, &case);
                // Only taking back what has been sent is refused. A stopped action
                // and one that has gone out may refuse more than that.
                if !stopped && step <= BEFORE_PUBLICATION {
                    let late = step == BEFORE_PUBLICATION;
                    let refuse = late && matches!(change, Cancelled | PersonWithdraws);
                    assert_eq!(applied.is_err(), refuse, "{schedule:?}: {applied:?}");
                }
                stopped |= stops(*change, step);
            }
        }
        if step < STEPS.len() && refused.is_none() {
            refused = service
                .step(&mut case, step)
                .err()
                .map(|error| (step, error));
        }
    }
    service.settle(1, 0);

    let goes_out = !stopped;
    let host = service.host();
    let end = host.inspect();
    let ledger = &end.control.ledger;
    assert_eq!(refused.is_none(), goes_out, "{schedule:?}: {refused:?}");
    assert_eq!(
        (end.executions, end.payload.as_slice()),
        if goes_out {
            (1, PAYLOAD)
        } else {
            (0, &b"initial"[..])
        },
        "{schedule:?}"
    );
    assert_eq!(
        (ledger.available, ledger.reserved, ledger.charged),
        if goes_out { (84, 0, 16) } else { (100, 0, 0) },
        "{schedule:?}"
    );
    assert_eq!(
        host.retained_publication_evidence(1).unwrap(),
        &case.evidence,
        "{schedule:?}: the judgment was adapted"
    );
    if let [(change, _)] = schedule {
        let kept = FileOversight::read_publication(service.root.store(), &profile()).unwrap();
        assert_eq!(kept, end);
        judged_again(&mut service, *change, end.executions);
    }
    refused
}

/// The same action on the world as it is now. Only a stop is for good.
fn judged_again(service: &mut Service, change: Change, before: u64) {
    service.world.seen = true;
    let again = service
        .judged(2, PAYLOAD)
        .and_then(|mut case| (0..STEPS.len()).try_for_each(|step| service.step(&mut case, step)));
    assert_eq!(again.is_ok(), change != Stopped, "{change:?}: {again:?}");
    let executions = service.host().inspect().executions;
    assert_eq!(
        executions,
        before + u64::from(change != Stopped),
        "{change:?}"
    );
}

#[test]
fn one_change_at_every_moment() {
    assert_eq!(run(&[]), None);
    for change in CHANGES {
        for before in 0..=STEPS.len() {
            let refused = run(&[(change, before)]);
            if let Some((step, why)) = &refused {
                assert!(
                    matches!(why, JournalError::Contract(_)),
                    "{change:?}: {why:?}"
                );
                assert!(*step >= before, "{change:?} stopped what was before it");
                println!(
                    "{change:?} at moment {before}: no {}, {why:?}",
                    STEPS[*step]
                );
            }
        }
    }
}

/// No second change repairs the first. The moments are after the review, before the
/// dispatch and before the publication.
#[test]
fn two_changes_in_every_order() {
    let mut pairs = Vec::new();
    for first in CHANGES {
        for second in CHANGES {
            for (one, two) in [(0, 0), (0, 2), (0, 3), (2, 2), (2, 3), (3, 3)] {
                pairs.push([(first, one), (second, two)]);
            }
        }
    }
    let workers = std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
    let went_out: usize = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..workers)
            .map(|worker| {
                let mine = pairs.iter().skip(worker).step_by(workers);
                scope.spawn(move || mine.filter(|pair| run(pair.as_slice()).is_none()).count())
            })
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .sum()
    });
    println!(
        "{{\"schema\":\"fa.publication-schedules/1\",\"changes\":{},\"pairs\":{},\"went_out\":{went_out}}}",
        CHANGES.len(),
        pairs.len()
    );
}

/// Actions that go out in each run of the costs.
const EFFECTS: u64 = 4;

/// What one attempt took: bytes of the history, what the last look compared, and the time of that
/// look with the sending.
#[derive(Clone, Copy)]
struct Attempt {
    bytes: u64,
    compared: RefinementBudget,
    time: Duration,
    last_look: Duration,
}

fn history(root: &Directory) -> u64 {
    let file = std::fs::metadata(root.store().join("delivery.bin")).unwrap();
    file.len()
}

/// The same actions in a service that does not look again.
fn without_the_last_look() -> Vec<Attempt> {
    let root = Directory::new();
    let (mut host, reviewer) = fixture::create(&root);
    (1..=EFFECTS)
        .map(|id| {
            let before = history(&root);
            let started = Instant::now();
            let keys = fixture::ready(&mut host, &reviewer, id, PAYLOAD);
            fixture::dispatch(&mut host, &keys);
            let sending = Instant::now();
            host.publish(host.revision(), id).unwrap();
            let last_look = sending.elapsed();
            host.reconcile(host.revision(), id).unwrap();
            Attempt {
                bytes: history(&root) - before,
                compared: RefinementBudget::default(),
                time: started.elapsed(),
                last_look,
            }
        })
        .collect()
}

/// Lets `EFFECTS` actions out while this happens before the last look of the first attempts, for
/// as many of them as `times` says. Returns the attempts that were in vain and those that were not.
fn while_it_changes(change: Change, times: [usize; EFFECTS as usize]) -> [Vec<Attempt>; 2] {
    let mut roomy = profile();
    roomy.delivery.total = 16 * EFFECTS;
    roomy.delivery.max_attempts = 32;
    roomy.delivery.max_deliveries = 32;
    roomy.human.max_requests = 32;
    let mut service = Service::with(roomy);
    let mut attempts = [Vec::new(), Vec::new()];
    let mut id = 0;
    for (done, changes) in (0..).zip(times) {
        for attempt in 0..=changes {
            id += 1;
            service.world.seen = true;
            let before = history(&service.root);
            let started = Instant::now();
            let mut case = service.judged(id, PAYLOAD).unwrap();
            for step in 0..BEFORE_PUBLICATION {
                service.step(&mut case, step).unwrap();
            }
            if attempt < changes {
                service.apply(change, &case).unwrap();
            }
            let sending = Instant::now();
            let sent = service.step(&mut case, BEFORE_PUBLICATION);
            let last_look = sending.elapsed();
            let in_vain = attempt < changes && stops(change, BEFORE_PUBLICATION);
            assert_eq!(sent.is_err(), in_vain, "{change:?}: {sent:?}");
            let report = service.host().publication_validation(id).unwrap();
            let compared = report.map_or_else(RefinementBudget::default, |report| report.spent);
            service.settle(id, 16 * done);
            attempts[usize::from(!in_vain)].push(Attempt {
                bytes: history(&service.root) - before,
                compared,
                time: started.elapsed(),
                last_look,
            });
            let now = service.host().inspect();
            let out = done + u64::from(!in_vain);
            assert_eq!(now.executions, out);
            assert_eq!(now.control.ledger.charged, 16 * out);
            if !in_vain {
                break;
            }
        }
    }
    attempts
}

/// Judges that have to look again are the price of never adapting an old yes (FA-062). The counts
/// are checked. The times belong to one machine and are only printed.
#[test]
fn what_it_costs_while_the_world_keeps_changing() {
    let never = [0; 4];
    let cases = [
        (Unrelated, never),
        (Unrelated, [1; 4]),
        (Rewritten, [0, 1, 0, 0]),
        (Rewritten, [1; 4]),
        (NewPolicy, [0, 1, 0, 0]),
        (NewPolicy, [1; 4]),
        (NewPolicy, [2; 4]),
        (Unseen, [0, 1, 0, 0]),
        (Unseen, [1; 4]),
        (TimePasses, [0, 1, 0, 0]),
        (TimePasses, [1; 4]),
        (Restarted, [0, 1, 0, 0]),
        (Restarted, [1; 4]),
    ];
    let mut calm = 0;
    for (change, times) in cases {
        let [in_vain, sent] = while_it_changes(change, times);
        let planned: usize = times.iter().sum();
        let harmless = !stops(change, BEFORE_PUBLICATION);
        assert_eq!(in_vain.len(), if harmless { 0 } else { planned });
        assert_eq!(sent.len() as u64, EFFECTS);
        let most = |all: &[Attempt]| all.iter().map(|it| it.bytes).max().unwrap_or(0);
        if times == never {
            calm = most(&sent);
        }
        // Looking again costs what the first look did. It does not grow with every change.
        assert!(most(&in_vain) <= 2 * calm && most(&sent) <= 2 * calm);
        print_costs(&format!("{change:?}"), planned, &sent, &in_vain);
    }
    print_costs("without the last look", 0, &without_the_last_look(), &[]);
}

fn print_costs(change: &str, changes: usize, sent: &[Attempt], in_vain: &[Attempt]) {
    for (what, all) in [("sent", sent), ("in vain", in_vain)] {
        let middle = |of: fn(&Attempt) -> Duration| {
            let mut times: Vec<_> = all.iter().map(of).collect();
            times.sort_unstable();
            times.get(times.len() / 2).map_or(0, Duration::as_micros)
        };
        let most = |of: fn(&Attempt) -> u64| all.iter().map(of).max().unwrap_or(0);
        println!(
            "{{\"schema\":\"fa.publication-churn/1\",\"change\":\"{change}\",\"changes\":{changes},\"what\":\"{what}\",\"attempts\":{},\"most_bytes\":{},\"most_steps\":{},\"most_value_bytes\":{},\"microseconds\":{},\"last_look_microseconds\":{}}}",
            all.len(),
            most(|it| it.bytes),
            most(|it| it.compared.steps),
            most(|it| it.compared.value_bytes),
            middle(|it| it.time),
            middle(|it| it.last_look),
        );
    }
}

/// The same schedules find it if the state is not looked at again.
#[test]
fn a_service_without_the_second_look_sends_what_nobody_approved() {
    let root = Directory::new();
    let (mut host, reviewer) = fixture::create(&root);
    let keys = fixture::ready(&mut host, &reviewer, 1, PAYLOAD);
    fixture::dispatch(&mut host, &keys);
    // The judges read a text that has been replaced since.
    let revision = host.input_revision(1).unwrap();
    host.inputs_unavailable(host.revision(), 1, revision)
        .unwrap();
    assert!(!host.publication_guard_required());
    assert!(matches!(
        host.publish(host.revision(), 1),
        Ok(EndpointOutcome::Executed { .. })
    ));
    assert!(matches!(
        run(&[(OtherView, BEFORE_PUBLICATION)]),
        Some((BEFORE_PUBLICATION, _))
    ));
}
