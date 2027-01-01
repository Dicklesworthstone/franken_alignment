//! Eighteen kinds of change between the judges' word and the publication, at every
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
#[path = "support/own_process.rs"]
mod own_process;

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
    /// More time than the person's yes is good for,
    TimePasses,
    /// or than the action itself has.
    DeadlinePasses,
    /// The judges decide about another request.
    OtherDecision,
    /// The keys for this action are tried on another one.
    Swapped,
}
use Change::*;

const CHANGES: [Change; 18] = [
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
    DeadlinePasses,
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
        | OtherMeaning | NewPolicy | Stopped | Restarted | DeadlinePasses => {
            before <= BEFORE_PUBLICATION
        }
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
    /// How many ticks the person's yes is good for.
    yes_lasts: u64,
    /// Whether the last publication came after the time of its yes or of its action.
    too_late: bool,
}

const PAYLOAD: &[u8] = b"visible";
/// The ticks that every action here has, from its proposal on.
const ACTION_LASTS: u64 = 100;

impl Service {
    fn new() -> Self {
        Self::with(profile())
    }

    /// The person's yes is good for as long as the action has time.
    fn with_a_long_yes(mut profile: FileOversightProfile) -> Self {
        profile.human.max_validity_ticks = ACTION_LASTS;
        let mut service = Self::with(profile);
        service.yes_lasts = ACTION_LASTS;
        service
    }

    fn with(profile: FileOversightProfile) -> Self {
        let limits = PublicationLimits {
            bindings: 64,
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
            yes_lasts: 30,
            too_late: false,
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
                let until = ElapsedTick(now.0 + self.yes_lasts);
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
                self.too_late = result.basis == PublicationBasis::DeadlineElapsed;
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
            TimePasses | DeadlinePasses => {
                world.now += if change == TimePasses {
                    31
                } else {
                    ACTION_LASTS
                };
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
/// The steps in which the service looks again.
const LOOKS: [usize; 3] = [0, BEFORE_DISPATCH, BEFORE_PUBLICATION];

/// What one attempt took.
#[derive(Default)]
struct Attempt {
    /// Bytes that it added to the history.
    bytes: u64,
    /// What each look compared.
    compared: [RefinementBudget; 3],
    /// The time of each step with a look.
    steps: [Duration; 3],
    time: Duration,
    /// How long the service took to start again from its history, if it did.
    start: Option<Duration>,
    refused: Option<String>,
}

impl Attempt {
    /// Steps and bytes that the looks compared.
    fn work(&self) -> [u64; 2] {
        let sum = |of: fn(&RefinementBudget) -> u64| self.compared.iter().map(of).sum();
        [sum(|look| look.steps), sum(|look| look.value_bytes)]
    }
}

/// Everything that was tried until one action went out. The last attempt is the one that did.
struct Effect {
    attacked: bool,
    attempts: Vec<Attempt>,
}

fn history(root: &Directory) -> u64 {
    let file = std::fs::metadata(root.store().join("delivery.bin")).unwrap();
    file.len()
}

/// The same actions in a service that does not look again.
fn without_the_looks() -> Vec<Effect> {
    let root = Directory::new();
    let (mut host, reviewer) = fixture::create(&root);
    let effect = |id| {
        let before = history(&root);
        let begun = Instant::now();
        let (action, inputs) = fixture::reviewed(&mut host, id, PAYLOAD);
        let step = Instant::now();
        let automatic = host
            .authorize(host.revision(), id, &inputs, fixture::snapshot())
            .unwrap();
        let authorize = step.elapsed();
        let request = host
            .request_human_approval(host.revision(), id + 1_000, id, &inputs, ElapsedTick(31))
            .unwrap();
        let revision = host.revision();
        let human = reviewer.approve(&mut host, revision, &request).unwrap();
        let keys = fixture::Keys {
            action,
            inputs,
            automatic,
            human,
            request,
        };
        let step = Instant::now();
        fixture::dispatch(&mut host, &keys);
        let dispatch = step.elapsed();
        let step = Instant::now();
        host.publish(host.revision(), id).unwrap();
        let publish = step.elapsed();
        host.reconcile(host.revision(), id).unwrap();
        let attempt = Attempt {
            bytes: history(&root) - before,
            steps: [authorize, dispatch, publish],
            time: begun.elapsed(),
            ..Attempt::default()
        };
        Effect {
            attacked: false,
            attempts: vec![attempt],
        }
    };
    (1..=EFFECTS).map(effect).collect()
}

/// Lets `EFFECTS` actions out while this happens before the last look of the first attempts, for
/// as many of them as `times` says. There the change costs the most: all the work has been done.
fn while_it_changes(change: Change, times: [usize; EFFECTS as usize]) -> Vec<Effect> {
    let mut roomy = profile();
    roomy.delivery.total = 16 * EFFECTS;
    roomy.delivery.max_attempts = 64;
    roomy.delivery.max_deliveries = 64;
    roomy.human.max_requests = 64;
    let mut service = if change == DeadlinePasses {
        Service::with_a_long_yes(roomy)
    } else {
        Service::with(roomy)
    };
    let mut effects = Vec::new();
    let mut id = 0;
    for (done, changes) in (0..).zip(times) {
        let mut attempts = Vec::new();
        for attempt in 0..=changes {
            id += 1;
            service.world.seen = true;
            let before = history(&service.root);
            let begun = Instant::now();
            let mut taken = Attempt::default();
            let mut case = service.judged(id, PAYLOAD).unwrap();
            let mut answer = Ok(());
            for step in 0..=BEFORE_PUBLICATION {
                assert_eq!(answer, Ok(()), "{change:?}: the change comes later");
                let changing = step == BEFORE_PUBLICATION && attempt < changes;
                if changing {
                    let changed = Instant::now();
                    service.apply(change, &case).unwrap();
                    taken.start = (change == Restarted).then(|| changed.elapsed());
                }
                let started = Instant::now();
                answer = service.step(&mut case, step);
                let needed = started.elapsed();
                let Some(look) = LOOKS.iter().position(|look| *look == step) else {
                    continue;
                };
                taken.steps[look] = needed;
                // What is too old, and what a service cannot send any more after a new start, is
                // refused without a look.
                let without = service.too_late || change == Restarted;
                if !(changing && without) {
                    let report = service.host().publication_validation(id).unwrap();
                    taken.compared[look] = report.expect("it has looked").spent;
                }
            }
            let in_vain = attempt < changes && stops(change, BEFORE_PUBLICATION);
            assert_eq!(answer.is_err(), in_vain, "{change:?}: {answer:?}");
            service.settle(id, 16 * done);
            taken.refused = answer.err().map(|error| match error {
                JournalError::Contract(_) if service.too_late => "TooLate".to_owned(),
                JournalError::Contract(error) => format!("{error:?}"),
                other => panic!("{change:?}: {other:?}"),
            });
            taken.bytes = history(&service.root) - before;
            taken.time = begun.elapsed();
            attempts.push(taken);
            let now = service.host().inspect();
            let out = done + u64::from(!in_vain);
            assert_eq!(now.executions, out);
            assert_eq!(now.control.ledger.charged, 16 * out);
            if !in_vain {
                break;
            }
        }
        effects.push(Effect {
            attacked: changes > 0,
            attempts,
        });
    }
    effects
}

/// Time can pass up to the last tick of an action, if the person's yes is good for as long.
#[test]
fn an_action_has_its_time_and_not_one_tick_more() {
    for late in [false, true] {
        let mut service = Service::with_a_long_yes(profile());
        let mut case = service.judged(1, PAYLOAD).unwrap();
        for step in 0..BEFORE_PUBLICATION {
            service.step(&mut case, step).unwrap();
        }
        service.world.now += ACTION_LASTS - u64::from(!late);
        service.tell_the_time().unwrap();
        let sent = service.step(&mut case, BEFORE_PUBLICATION);
        assert_eq!((sent.is_err(), service.too_late), (late, late), "{sent:?}");
        service.settle(1, 0);
        let now = service.host().inspect();
        let charged = now.control.ledger.charged;
        let expected = if late { (0, 0) } else { (1, 16) };
        assert_eq!((now.executions, charged), expected);
    }
}

const ONCE: [usize; 4] = [0, 1, 0, 0];
const ALWAYS: [usize; 4] = [1; 4];
const COSTS: [(Change, [usize; 4]); 17] = [
    (Unrelated, [0; 4]),
    (Unrelated, ALWAYS),
    (Rewritten, ONCE),
    (Rewritten, ALWAYS),
    (Rewritten, [7; 4]),
    (NewPolicy, ONCE),
    (NewPolicy, ALWAYS),
    (NewPolicy, [2; 4]),
    (NewPolicy, [7; 4]),
    (Unseen, ONCE),
    (Unseen, ALWAYS),
    (TimePasses, ONCE),
    (TimePasses, ALWAYS),
    (DeadlinePasses, ONCE),
    (DeadlinePasses, ALWAYS),
    (Restarted, ONCE),
    (Restarted, ALWAYS),
];

/// Judges that have to look again are the price of never adapting an old yes (FA-062). What is
/// compared and written is checked. Times belong to one machine and are only printed.
#[test]
fn what_it_costs_while_the_world_keeps_changing() {
    own_process::for_each_case(
        "what_it_costs_while_the_world_keeps_changing",
        COSTS.len() + 1,
        |case| match COSTS.get(case) {
            Some((change, times)) => costs(*change, *times),
            None => print_costs("without the looks", &without_the_looks()),
        },
    );
}

fn costs(change: Change, times: [usize; EFFECTS as usize]) {
    let before = own_process::forget_the_peak();
    let effects = while_it_changes(change, times);
    let peak = own_process::peak_kib().zip(before);
    let proposals: usize = effects.iter().map(|effect| effect.attempts.len()).sum();
    // The program itself is in this number too, as far as it has been used.
    if let Some(kib) = peak.map(|(peak, before)| peak.saturating_sub(before)) {
        println!(
            "{{\"schema\":\"fa.publication-memory/1\",\"change\":\"{change:?}\",\"proposals\":{proposals},\"peak_kib\":{kib}}}"
        );
        assert!(kib < 65_536, "{change:?}: {kib} KiB");
    }
    let name = format!("{change:?} {}", times.iter().sum::<usize>());
    print_costs(&name, &effects);

    let calm = while_it_changes(Unrelated, [0; 4]);
    let usual = |of: fn(&Attempt) -> u64| {
        let first = calm.iter().map(|effect| of(&effect.attempts[0]));
        first.max().unwrap()
    };
    let harmless = !stops(change, BEFORE_PUBLICATION);
    for (effect, changes) in effects.iter().zip(times) {
        let (sent, in_vain) = effect.attempts.split_last().unwrap();
        assert_eq!(in_vain.len(), if harmless { 0 } else { changes });
        assert!(sent.refused.is_none() && in_vain.iter().all(|it| it.refused.is_some()));
        // Nothing goes out without three looks.
        assert!(sent.compared.iter().all(|look| look.steps > 0));
        for attempt in &effect.attempts {
            // Looking again costs what the first time did. It does not grow with every change.
            assert!(attempt.bytes <= 2 * usual(|it| it.bytes));
            assert!(attempt.work()[0] <= 2 * usual(|it| it.work()[0]));
            assert!(attempt.work()[1] <= 2 * usual(|it| it.work()[1]));
        }
    }
}

/// Once for all actions, and once for those during which the change happened.
fn print_costs(change: &str, effects: &[Effect]) {
    for (over, attacked) in [("every action", false), ("the attacked ones", true)] {
        let counted = effects.iter().filter(|effect| effect.attacked || !attacked);
        let counted: Vec<&Effect> = counted.collect();
        if counted.is_empty() {
            continue;
        }
        let tried: Vec<&Attempt> = counted.iter().flat_map(|it| &it.attempts).collect();
        let mut refused = BTreeMap::new();
        for reason in tried.iter().filter_map(|it| it.refused.as_ref()) {
            *refused.entry(reason).or_insert(0) += 1;
        }
        let middle = |mut times: Vec<Duration>| {
            times.sort_unstable();
            times.get(times.len() / 2).map_or(0, Duration::as_micros)
        };
        let steps = [0, 1, 2].map(|look| middle(tried.iter().map(|it| it.steps[look]).collect()));
        let whole =
            |effect: &&Effect| -> Duration { effect.attempts.iter().map(|it| it.time).sum() };
        let bytes: u64 = tried.iter().map(|it| it.bytes).sum();
        let compared = [0, 1].map(|kind| tried.iter().map(|it| it.work()[kind]).sum::<u64>());
        let per = |sum: u64| {
            let (proposals, sent) = (tried.len() as f64, counted.len() as f64);
            format!("[{:.1},{:.1}]", sum as f64 / proposals, sum as f64 / sent)
        };
        println!(
            "{{\"schema\":\"fa.publication-churn/2\",\"change\":\"{change}\",\"over\":\"{over}\",\"sent\":{},\"proposals\":{},\"refused\":{refused:?},\"per_proposal_and_per_sent\":{{\"compared_steps\":{},\"compared_bytes\":{},\"history_bytes\":{}}},\"microseconds\":{{\"authorize_dispatch_publish\":{steps:?},\"action\":{},\"start_again\":{}}}}}",
            counted.len(),
            tried.len(),
            per(compared[0]),
            per(compared[1]),
            per(bytes),
            middle(counted.iter().map(whole).collect()),
            middle(tried.iter().filter_map(|it| it.start).collect()),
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
