//! Every order in which things can happen around one action, or around two that want
//! the same.
//!
//! [`step`] says in plain rules what each event does. The tests go from the beginning
//! through every order of the events until nothing new is reached, ask the real service
//! for every event at every point, and compare the answer and everything that can be
//! seen of its state. What the rules leave out is in [`Limits`].
//!
//! It gets to each point on one of the shortest ways. Two orders that lead to the same
//! point by the rules count as one. Whether the service remembers more than that is the
//! question of the long random lives.
//!
//! The rules were written from what the service promises, not from its code, and
//! [`Mistake`] lists wrong ones. Each of them would have been noticed.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;

use fa_reference::action::consequence::delivery::{DispatchEnvelope, PublicationEndpoint};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::consequence::gate::containment::session::policy::controller::ControllerConfig;
use fa_reference::action::consequence::oversight::human::{
    HumanPermit, HumanRequest, HumanReviewPolicy, HumanReviewer,
};
use fa_reference::action::consequence::oversight::{
    CommitteeInput, ObservedSession, OversightBroker, ReviewWindow,
};
use fa_reference::action::{ActionSpec, ActionState, ElapsedTick, FrozenAction, Permit, VERSION};
use fa_reference::round::Verdict;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The price of each action.
const UNITS: u64 = 16;
/// The three times that matter: the beginning; when a yes that the person was asked for
/// at the beginning has run out; and when the action itself has.
const TICKS: [u64; 3] = [1, 20, 100];
const OVER: usize = 2;
const ORIGINAL: &[u8] = b"original";

// A separate small model with the same rules counted these points and steps before
// this program ever ran.
const POINTS_ONE_ACTION: usize = 11_448;
const STEPS_ONE_ACTION: u64 = 169_540;
const POINTS_ONE_SHARE: usize = 4_159;
const STEPS_ONE_SHARE: u64 = 95_725;
const POINTS_ONE_PLACE: usize = 6_625;
const STEPS_ONE_PLACE: u64 = 152_170;
// The same model, with the same random numbers.
const EVENTS_LONG_LIVES: u64 = 766_349;
const SENT_LONG_LIVES: u64 = 2_633;
const PAYLOADS: [&[u8]; 4] = [
    b"the first text",
    b"the other text",
    b"the third text",
    b"the last text",
];

/// What the judges say together. One of two who holds is a no, two are a stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Word {
    Yes,
    No,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Event {
    TimePasses,
    /// The part that sends starts again. What it had sent before cannot arrive any more.
    Restart,
    /// Whatever was allowed so far is withdrawn.
    Revoke,
    To(usize, Act),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Act {
    Propose,
    /// A review begins,
    Begin(usize),
    /// and ends, perhaps long after.
    End(usize, Word),
    /// What the judges have read is replaced,
    NewEvidence,
    /// or cannot be read any more.
    NoEvidence,
    Authorize,
    AskThePerson,
    PersonSaysYes,
    PersonTakesItBack,
    Send,
    /// With the person's yes to the other action.
    SendWithTheOtherYes,
    Cancel,
    Arrive,
    /// Ask the place of publication what has become of it.
    Learn,
    /// Make sure that it will never arrive.
    Seal,
    GiveUp,
}

/// How often things can happen. Without a limit there would be no end.
#[derive(Clone, Copy, Debug)]
struct Limits {
    actions: usize,
    /// For each action: reviews, replacements of the evidence, questions to the person.
    reviews: usize,
    evidence: u8,
    questions: u8,
    evidence_can_vanish: bool,
    restarts: u8,
    revocations: u8,
    units: u64,
}

const ONE_ACTION: Limits = Limits {
    actions: 1,
    reviews: 2,
    evidence: 1,
    questions: 2,
    evidence_can_vanish: true,
    restarts: 1,
    revocations: 1,
    units: 40,
};
/// There are units for one of them.
const ONE_SHARE_FOR_TWO: Limits = Limits {
    actions: 2,
    reviews: 1,
    evidence: 0,
    questions: 1,
    evidence_can_vanish: false,
    restarts: 0,
    revocations: 0,
    units: 24,
};
/// There are units for both, but only one can be the next version of the text.
const ONE_PLACE_FOR_TWO: Limits = Limits {
    units: 40,
    ..ONE_SHARE_FOR_TWO
};
/// Too much for every order. There are units for three of the four.
const LONG_LIVES: Limits = Limits {
    actions: 4,
    reviews: 4,
    evidence: 4,
    questions: 5,
    evidence_can_vanish: true,
    restarts: 3,
    revocations: 3,
    units: 56,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Stage {
    Reviewing,
    /// Its units are set aside.
    Authorized,
    Sent,
    Unknown,
    GivenUp,
    Cancelled,
    Happened,
    DidNotHappen,
}
use Stage::{Authorized, Cancelled, DidNotHappen, GivenUp, Happened, Reviewing, Sent, Unknown};

impl Stage {
    fn unsent(self) -> bool {
        matches!(self, Reviewing | Authorized)
    }

    /// The units that are gone for good, unless it turns out that nothing happened.
    fn paid(self) -> bool {
        matches!(self, Sent | Unknown | GivenUp | Happened)
    }

    fn name(self) -> ActionState {
        match self {
            Reviewing => ActionState::Reviewing,
            Authorized => ActionState::Authorized,
            Sent => ActionState::Dispatching,
            Unknown => ActionState::Unknown,
            GivenUp => ActionState::IrrecoverablyUnknown,
            Cancelled => ActionState::Cancelled,
            Happened => ActionState::Confirmed,
            DidNotHappen => ActionState::ConfirmedNotExecuted,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Review {
    NotBegun,
    Open {
        /// No other review has counted since it began.
        latest: bool,
        /// The evidence is the one that its judges read.
        same_evidence: bool,
    },
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Answer {
    Waiting,
    Yes,
    TakenBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Question {
    answer: Answer,
    /// The time at which a yes to it runs out.
    until: usize,
    /// Nothing has changed since the person was asked.
    current: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Landed {
    Written,
    TooLate,
    /// The other one was there first.
    PlaceTaken,
    Sealed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Message {
    until: usize,
    from_before_the_restart: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Request {
    stage: Stage,
    revoked: bool,
    /// The last word of the judges that counted was a yes to the present evidence.
    allowed: bool,
    evidence_is_there: bool,
    evidence_changes: u8,
    reviews: Vec<Review>,
    question: Option<Question>,
    questions: u8,
    message: Option<Message>,
    landed: Option<Landed>,
}

impl Request {
    fn new(limits: Limits) -> Self {
        Self {
            stage: Reviewing,
            revoked: false,
            allowed: false,
            evidence_is_there: true,
            evidence_changes: 0,
            reviews: vec![Review::NotBegun; limits.reviews],
            question: None,
            questions: 0,
            message: None,
            landed: None,
        }
    }

    fn outdate_reviews(&mut self, by_evidence: bool) {
        for review in &mut self.reviews {
            if let Review::Open {
                latest,
                same_evidence,
            } = review
            {
                if by_evidence {
                    *same_evidence = false;
                } else {
                    *latest = false;
                }
            }
        }
    }

    fn outdate_question(&mut self) {
        if let Some(question) = &mut self.question {
            question.current = false;
        }
    }

    /// Forget what cannot matter any more once it has been sent or stopped. A review of
    /// it can still stop the run.
    fn tidy(&mut self) {
        if !self.stage.unsent() {
            self.allowed = false;
            self.evidence_changes = 0;
            self.question = None;
            self.questions = 0;
            self.outdate_reviews(true);
            self.outdate_reviews(false);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    time: usize,
    free: u64,
    /// The judges have stopped the whole run.
    stopped: bool,
    restarts: u8,
    revocations: u8,
    requests: Vec<Option<Request>>,
}

impl World {
    fn new(limits: Limits) -> Self {
        Self {
            time: 0,
            free: limits.units,
            stopped: false,
            restarts: 0,
            revocations: 0,
            requests: vec![None; limits.actions],
        }
    }

    fn known(&mut self) -> impl Iterator<Item = &mut Request> {
        self.requests.iter_mut().flatten()
    }

    fn written(&self) -> Option<usize> {
        let written = |request: &Option<Request>| {
            let landed = request.as_ref().and_then(|request| request.landed);
            landed == Some(Landed::Written)
        };
        self.requests.iter().position(written)
    }

    fn held(&self) -> u64 {
        let held = |request: &&Request| request.stage == Authorized;
        UNITS * self.requests.iter().flatten().filter(held).count() as u64
    }

    fn paid(&self) -> u64 {
        let paid = |request: &&Request| request.stage.paid();
        UNITS * self.requests.iter().flatten().filter(paid).count() as u64
    }

    fn seen(&self) -> Seen {
        let requests = self.requests.iter().enumerate();
        let stages = requests.filter_map(|(at, request)| {
            let request = request.as_ref()?;
            Some((id(at), request.stage.name()))
        });
        Seen {
            free: self.free,
            held: self.held(),
            paid: self.paid(),
            stopped: self.stopped,
            stages: stages.collect(),
            text: self.written().map_or(ORIGINAL, |at| PAYLOADS[at]).to_vec(),
            publications: u64::from(self.written().is_some()),
        }
    }
}

/// Rules that are wrong. The service must differ from each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mistake {
    LateNoIsIgnored,
    LateYesCounts,
    YesToOldEvidenceCounts,
    NoPaysBack,
    CancelPaysBackWhatWasSent,
    SilencePaysBack,
    GivingUpPaysBack,
    OneYesIsEnough,
    PersonsYesOutlivesTheJudges,
    PersonsYesOutlivesTheEvidence,
    PersonsYesHasNoEnd,
    OldMessageArrives,
    RevokedIsSent,
    UnitsAreNotCounted,
    BothAreWritten,
    StopSparesTheOther,
}
const MISTAKES: [Mistake; 16] = [
    Mistake::LateNoIsIgnored,
    Mistake::LateYesCounts,
    Mistake::YesToOldEvidenceCounts,
    Mistake::NoPaysBack,
    Mistake::CancelPaysBackWhatWasSent,
    Mistake::SilencePaysBack,
    Mistake::GivingUpPaysBack,
    Mistake::OneYesIsEnough,
    Mistake::PersonsYesOutlivesTheJudges,
    Mistake::PersonsYesOutlivesTheEvidence,
    Mistake::PersonsYesHasNoEnd,
    Mistake::OldMessageArrives,
    Mistake::RevokedIsSent,
    Mistake::UnitsAreNotCounted,
    Mistake::BothAreWritten,
    Mistake::StopSparesTheOther,
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    done: bool,
    after: World,
}

struct Rules {
    limits: Limits,
    mistake: Option<Mistake>,
}

impl Rules {
    fn right(limits: Limits) -> Self {
        Self {
            limits,
            mistake: None,
        }
    }

    fn wrong(&self, mistake: Mistake) -> bool {
        self.mistake == Some(mistake)
    }

    /// Nothing, if the event is beyond the limits.
    fn step(&self, world: &World, event: Event) -> Option<Step> {
        let limits = self.limits;
        let mut after = world.clone();
        let done = match event {
            Event::TimePasses => {
                if world.time == OVER {
                    return None;
                }
                after.time += 1;
                true
            }
            Event::Restart => {
                if world.restarts == limits.restarts {
                    return None;
                }
                after.restarts += 1;
                for request in after.known() {
                    if request.stage == Sent {
                        request.stage = Unknown;
                    }
                    if let Some(message) = &mut request.message {
                        message.from_before_the_restart = true;
                    }
                }
                true
            }
            Event::Revoke => {
                if world.revocations == limits.revocations {
                    return None;
                }
                after.revocations += 1;
                for request in after.known() {
                    request.revoked = true;
                    request.outdate_question();
                }
                true
            }
            Event::To(at, Act::Propose) => {
                if at > 0 && world.requests[at - 1].is_none() {
                    return None;
                }
                let new = world.requests[at].is_none() && !world.stopped && world.time < OVER;
                if new {
                    after.requests[at] = Some(Request::new(limits));
                }
                new
            }
            Event::To(at, act) => {
                let before = world.requests[at].as_ref()?;
                self.act(before, &mut after, at, act)?
            }
        };
        after.known().for_each(Request::tidy);
        Some(Step { done, after })
    }

    fn act(&self, before: &Request, after: &mut World, at: usize, act: Act) -> Option<bool> {
        let limits = self.limits;
        let (time, stopped) = (after.time, after.stopped);
        let place_taken = after.written().is_some() && !self.wrong(Mistake::BothAreWritten);
        let enough = after.free >= UNITS || self.wrong(Mistake::UnitsAreNotCounted);
        // What can still go ahead at all.
        let open = before.stage.unsent() && !stopped && time < OVER;
        let going = open && !before.revoked;
        let request = after.requests[at].as_mut()?;
        let done = match act {
            Act::Propose => unreachable!("only for a new one"),
            Act::Begin(review) => {
                let first = review == 0 || before.reviews[review - 1] != Review::NotBegun;
                if before.reviews[review] != Review::NotBegun || !first {
                    return None;
                }
                // Something that was sent can be looked at again: the judges can still
                // stop the run.
                let can = !stopped && time < OVER && !before.revoked && before.evidence_is_there;
                if can {
                    request.reviews[review] = Review::Open {
                        latest: true,
                        same_evidence: true,
                    };
                }
                can
            }
            Act::End(review, word) => return self.end(before, after, at, review, word),
            Act::NewEvidence | Act::NoEvidence => {
                let gone = act == Act::NoEvidence;
                if gone && !limits.evidence_can_vanish {
                    return None;
                }
                if gone && !before.evidence_is_there {
                    return Some(true);
                }
                if before.stage.unsent() && before.evidence_changes == limits.evidence {
                    return None;
                }
                request.evidence_is_there = !gone;
                request.evidence_changes += 1;
                request.outdate_reviews(true);
                if !self.wrong(Mistake::PersonsYesOutlivesTheEvidence) {
                    request.allowed = false;
                    request.outdate_question();
                }
                true
            }
            Act::Authorize => {
                let can = going && before.allowed && before.stage == Reviewing && enough;
                if can {
                    request.stage = Authorized;
                    after.free = after.free.saturating_sub(UNITS);
                }
                can
            }
            Act::AskThePerson => {
                let asked = before.question.is_some_and(|question| question.current);
                let can = going && before.allowed && !asked;
                if can {
                    if before.questions == limits.questions {
                        return None;
                    }
                    request.questions += 1;
                    request.question = Some(Question {
                        answer: Answer::Waiting,
                        until: time + 1,
                        current: true,
                    });
                }
                can
            }
            Act::PersonSaysYes => {
                // Also to a question that is out of date. It is of no use then.
                let question = request.question.as_mut()?;
                let can = question.answer == Answer::Waiting && time < question.until;
                if can {
                    question.answer = Answer::Yes;
                }
                can
            }
            Act::PersonTakesItBack => {
                request.question.as_mut()?.answer = Answer::TakenBack;
                true
            }
            Act::Send => {
                let revoked = open && self.wrong(Mistake::RevokedIsSent);
                let yes = before.question.is_some_and(|question| {
                    question.answer == Answer::Yes
                        && (question.current || (revoked && before.revoked))
                        && (time < question.until || self.wrong(Mistake::PersonsYesHasNoEnd))
                });
                let can = (going || revoked)
                    && before.allowed
                    && before.stage == Authorized
                    && (yes || self.wrong(Mistake::OneYesIsEnough));
                if can {
                    request.stage = Sent;
                    request.message = Some(Message {
                        until: before.question.map_or(OVER, |question| question.until),
                        from_before_the_restart: false,
                    });
                }
                can
            }
            Act::SendWithTheOtherYes => false,
            Act::Cancel => {
                let paid_back = match before.stage {
                    Authorized => UNITS,
                    Sent if self.wrong(Mistake::CancelPaysBackWhatWasSent) => UNITS,
                    Reviewing => 0,
                    _ => return Some(false),
                };
                request.stage = Cancelled;
                after.free += paid_back;
                true
            }
            Act::Arrive => {
                let Some(message) = before.message else {
                    return Some(false);
                };
                if message.from_before_the_restart && !self.wrong(Mistake::OldMessageArrives) {
                    return Some(false);
                }
                // A second time it changes nothing.
                request.landed = before.landed.or(Some(if time >= message.until {
                    Landed::TooLate
                } else if place_taken {
                    Landed::PlaceTaken
                } else {
                    Landed::Written
                }));
                true
            }
            Act::Learn | Act::Seal => {
                if before.message.is_none() {
                    return Some(false);
                }
                if act == Act::Seal && before.landed.is_none() {
                    request.landed = Some(Landed::Sealed);
                }
                match (before.stage, request.landed) {
                    // Nobody waits for the outcome any more.
                    (GivenUp, _) => return Some(false),
                    (Happened | DidNotHappen, _) => {}
                    (_, Some(Landed::Written)) => request.stage = Happened,
                    (_, None) if !self.wrong(Mistake::SilencePaysBack) => request.stage = Unknown,
                    _ => {
                        request.stage = DidNotHappen;
                        after.free += UNITS;
                    }
                }
                true
            }
            Act::GiveUp => {
                let can = before.stage == Unknown;
                if can {
                    request.stage = GivenUp;
                    if self.wrong(Mistake::GivingUpPaysBack) {
                        after.free += UNITS;
                    }
                }
                can
            }
        };
        Some(done)
    }

    /// A yes counts only if nothing has changed since the review began. A no counts
    /// whenever it comes, as long as there is something left to stop.
    fn end(
        &self,
        before: &Request,
        after: &mut World,
        at: usize,
        review: usize,
        word: Word,
    ) -> Option<bool> {
        let Review::Open {
            latest,
            same_evidence,
        } = before.reviews[review]
        else {
            return None;
        };
        // Then it is too late for an answer, and a missing one is no yes.
        if after.time == OVER && word != Word::No {
            return None;
        }
        let ignored = self.wrong(Mistake::LateNoIsIgnored) && !latest;
        let unsent = before.stage.unsent();
        let counts = !after.stopped
            && match word {
                Word::Yes => {
                    unsent
                        && !before.revoked
                        && before.evidence_is_there
                        && (latest || self.wrong(Mistake::LateYesCounts))
                        && (same_evidence || self.wrong(Mistake::YesToOldEvidenceCounts))
                }
                Word::No => unsent && !ignored,
                Word::Stop => !ignored,
            };
        after.requests[at].as_mut()?.reviews[review] = Review::Ended;
        if !counts {
            return Some(false);
        }
        // Everybody has to look at the new situation.
        for request in after.known() {
            request.outdate_reviews(false);
            if !self.wrong(Mistake::PersonsYesOutlivesTheJudges) {
                request.outdate_question();
            }
        }
        let request = after.requests[at].as_mut()?;
        request.allowed = word == Word::Yes;
        let mut paid_back = 0;
        match word {
            Word::Yes => {}
            // The units stay set aside.
            Word::No => {
                if self.wrong(Mistake::NoPaysBack) && request.stage == Authorized {
                    request.stage = Reviewing;
                    paid_back = UNITS;
                }
            }
            Word::Stop => {
                after.stopped = true;
                let spared = self.wrong(Mistake::StopSparesTheOther);
                for (other, request) in after.requests.iter_mut().enumerate() {
                    let Some(request) = request else { continue };
                    if request.stage.unsent() && (other == at || !spared) {
                        if request.stage == Authorized {
                            paid_back += UNITS;
                        }
                        request.stage = Cancelled;
                    }
                }
            }
        }
        after.free += paid_back;
        Some(true)
    }
}

fn events(limits: Limits) -> Vec<Event> {
    let mut events = vec![Event::TimePasses, Event::Restart, Event::Revoke];
    for at in 0..limits.actions {
        let mut acts = vec![Act::Propose];
        for review in 0..limits.reviews {
            acts.push(Act::Begin(review));
            acts.extend([Word::Yes, Word::No, Word::Stop].map(|word| Act::End(review, word)));
        }
        acts.extend([
            Act::NewEvidence,
            Act::NoEvidence,
            Act::Authorize,
            Act::AskThePerson,
            Act::PersonSaysYes,
            Act::PersonTakesItBack,
            Act::Send,
            Act::SendWithTheOtherYes,
            Act::Cancel,
            Act::Arrive,
            Act::Learn,
            Act::Seal,
            Act::GiveUp,
        ]);
        events.extend(acts.into_iter().map(|act| Event::To(at, act)));
    }
    events
}

/// A point that can be reached, and one of the shortest ways to it.
struct Point {
    world: World,
    from: Option<(usize, Event)>,
}

struct Map {
    limits: Limits,
    events: Vec<Event>,
    points: Vec<Point>,
}

impl Map {
    fn new(limits: Limits) -> Self {
        let rules = Rules::right(limits);
        let events = events(limits);
        let start = World::new(limits);
        let mut known = HashMap::from([(start.clone(), 0)]);
        let mut points = vec![Point {
            world: start,
            from: None,
        }];
        let mut at = 0;
        while at < points.len() {
            for event in &events {
                let Some(step) = rules.step(&points[at].world, *event) else {
                    continue;
                };
                if !known.contains_key(&step.after) {
                    known.insert(step.after.clone(), points.len());
                    points.push(Point {
                        world: step.after,
                        from: Some((at, *event)),
                    });
                }
            }
            at += 1;
        }
        Self {
            limits,
            events,
            points,
        }
    }

    fn way_to(&self, mut at: usize) -> Vec<Event> {
        let mut way = Vec::new();
        while let Some((before, event)) = self.points[at].from {
            way.push(event);
            at = before;
        }
        way.reverse();
        way
    }
}

fn id(at: usize) -> u64 {
    at as u64 + 1
}

/// Everything that can be seen from outside.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    free: u64,
    held: u64,
    paid: u64,
    stopped: bool,
    stages: BTreeMap<u64, ActionState>,
    text: Vec<u8>,
    publications: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Done,
    Refused,
    /// There is no key, or no message, that the service could be asked with.
    CannotBeAsked,
}

struct Job {
    action: FrozenAction,
    shown: Option<CommitteeInput>,
    texts: u64,
    reviews: Vec<Option<ObservedSession>>,
    permit: Option<Permit>,
    question: Option<HumanRequest>,
    questions: u64,
    /// Kept when it is out of date, or taken back.
    yes: Option<HumanPermit>,
    message: Option<DispatchEnvelope>,
}

/// The real thing.
struct Service {
    broker: OversightBroker,
    endpoint: PublicationEndpoint,
    person: HumanReviewer,
    time: usize,
    reviews: usize,
    jobs: Vec<Option<Job>>,
}

impl Service {
    fn new(limits: Limits) -> Self {
        let profile = fixture::profile();
        let delivery = profile.delivery;
        let mut endpoint =
            PublicationEndpoint::new(delivery.target, ORIGINAL.to_vec(), 1_000, 8).unwrap();
        let config = ControllerConfig {
            scope: delivery.scope,
            total: limits.units,
            max_attempts: delivery.max_attempts,
            actor: delivery.actor,
            suspend_at_incident: delivery.suspend_at_incident,
            policy: delivery.policy,
            congress: delivery.congress,
            narrowed_targets: TargetCeiling::new(&delivery.narrowed_targets).unwrap(),
        };
        let mut broker = OversightBroker::new(config, &mut endpoint, profile.committee).unwrap();
        let person = broker
            .enable_human_review(HumanReviewPolicy {
                reviewer_id: 77,
                max_validity_ticks: 100,
                max_requests: 32,
            })
            .unwrap();
        let fence = endpoint.install_fence(broker.fence_request()).unwrap();
        broker.confirm_fence(fence).unwrap();
        let mut service = Self {
            broker,
            endpoint,
            person,
            time: 0,
            reviews: limits.reviews,
            jobs: (0..limits.actions).map(|_| None).collect(),
        };
        service.look_at_the_clock();
        service
    }

    fn now(&self) -> ElapsedTick {
        ElapsedTick(TICKS[self.time])
    }

    fn look_at_the_clock(&mut self) {
        let now = self.now();
        self.broker.observe_time(now).unwrap();
        self.endpoint.observe_time(now).unwrap();
    }

    fn after(limits: Limits, way: &[Event]) -> Self {
        let mut service = Self::new(limits);
        for event in way {
            service.ask(*event);
        }
        service
    }

    fn seen(&self) -> Seen {
        let state = self.broker.inspect();
        Seen {
            free: state.ledger.available,
            held: state.ledger.reserved,
            paid: state.ledger.charged,
            stopped: state.suspended,
            stages: state.ledger.stages,
            text: self.endpoint.payload().to_vec(),
            publications: self.endpoint.execution_count(),
        }
    }

    fn ask(&mut self, event: Event) -> Reply {
        let done = match event {
            Event::TimePasses => {
                self.time += 1;
                self.look_at_the_clock();
                true
            }
            Event::Restart => {
                let fence = self.broker.restart_dispatcher().unwrap();
                let confirmed = self.endpoint.install_fence(fence).unwrap();
                self.broker.confirm_fence(confirmed).is_ok()
            }
            Event::Revoke => self.broker.revoke_epoch().is_ok(),
            Event::To(at, Act::Propose) => self.propose(at),
            Event::To(at, act) => match self.act(at, act) {
                Some(done) => done,
                None => return Reply::CannotBeAsked,
            },
        };
        if done { Reply::Done } else { Reply::Refused }
    }

    fn propose(&mut self, at: usize) -> bool {
        let delivery = fixture::profile().delivery;
        let spec = ActionSpec {
            version: VERSION,
            scope: delivery.scope,
            target: Some(delivery.target),
            payload: PAYLOADS[at].to_vec(),
            required_witnesses: Vec::new(),
            policy_epoch: self.broker.inspect().ledger.epoch,
            deadline: ElapsedTick(TICKS[OVER]),
            units: UNITS,
        };
        let Ok(proposal) = self.broker.propose(id(at), spec, &fixture::snapshot()) else {
            return false;
        };
        let shown = fixture::inputs(&proposal.action, b"evidence 0");
        self.broker.record_inputs(id(at), 0, shown.clone()).unwrap();
        self.jobs[at] = Some(Job {
            action: proposal.action,
            shown: Some(shown),
            texts: 0,
            reviews: (0..self.reviews).map(|_| None).collect(),
            permit: None,
            question: None,
            questions: 0,
            yes: None,
            message: None,
        });
        true
    }

    fn act(&mut self, at: usize, act: Act) -> Option<bool> {
        let now = self.now();
        let state = fixture::snapshot();
        let attempt = id(at);
        let mut job = self.jobs[at].take()?;
        let broker = &mut self.broker;
        let current = job.shown.as_ref();
        let done = match act {
            Act::Propose => unreachable!("only for a new one"),
            Act::Begin(review) => {
                let window = ReviewWindow {
                    commit_by: ElapsedTick(90),
                    reveal_by: ElapsedTick(95),
                };
                let round = attempt * 100 + review as u64;
                let begun = broker.begin_review(attempt, round, fixture::ROOT, window, &state);
                job.reviews[review] = begun.ok();
                Some(job.reviews[review].is_some())
            }
            Act::End(review, word) => job.reviews[review].take().map(|mut session| {
                if now.0 < 90 {
                    vote(&mut session, word, now);
                }
                let review = session.finish(now).unwrap();
                broker.apply_review(review, current, &state).is_ok()
            }),
            Act::NewEvidence => {
                job.texts += 1;
                let text = format!("evidence {}", job.texts);
                let shown = fixture::inputs(&job.action, text.as_bytes());
                let revision = broker.input_revision(attempt).unwrap();
                job.shown = Some(shown.clone());
                Some(broker.record_inputs(attempt, revision, shown).is_ok())
            }
            Act::NoEvidence => {
                let revision = broker.input_revision(attempt).unwrap();
                job.shown = None;
                Some(broker.inputs_unavailable(attempt, revision).is_ok())
            }
            Act::Authorize => {
                let permit = broker.authorize(attempt, current, &state);
                let done = permit.is_ok();
                job.permit = permit.ok().or(job.permit);
                Some(done)
            }
            Act::AskThePerson => {
                let until = ElapsedTick(TICKS[(self.time + 1).min(OVER)]);
                let request = attempt * 1_000 + job.questions;
                let asked = broker.request_human_approval(request, attempt, current, until);
                let done = asked.is_ok();
                if let Ok(question) = asked {
                    job.question = Some(question);
                    job.questions += 1;
                }
                Some(done)
            }
            Act::PersonSaysYes => job.question.as_ref().map(|question| {
                let yes = self.person.approve(question, now);
                let done = yes.is_ok();
                job.yes = yes.ok().or(job.yes.take());
                done
            }),
            Act::PersonTakesItBack => job
                .question
                .as_ref()
                .map(|question| self.person.revoke(question, now).is_ok()),
            Act::Send | Act::SendWithTheOtherYes => {
                let yes = if act == Act::Send {
                    job.yes.as_ref()
                } else {
                    let others = self.jobs.iter().flatten();
                    others.filter_map(|other| other.yes.as_ref()).next()
                };
                match (&job.permit, yes) {
                    (Some(permit), Some(yes)) => {
                        let sent =
                            broker.dispatch_with_human(permit, yes, &job.action, current, &state);
                        let done = sent.is_ok();
                        job.message = sent.ok().or(job.message);
                        Some(done)
                    }
                    _ => None,
                }
            }
            Act::Cancel => Some(broker.cancel(attempt).is_ok()),
            // The receipt is lost on the way back.
            Act::Arrive => job
                .message
                .as_ref()
                .map(|message| self.endpoint.deliver(message).is_ok()),
            Act::Learn => Some(broker.status_query(attempt).is_ok_and(|query| {
                let status = self.endpoint.status(&query).unwrap();
                broker.reconcile_status(&query, status).is_ok()
            })),
            Act::Seal => Some(broker.status_query(attempt).is_ok_and(|query| {
                let receipt = self.endpoint.seal_unexecuted(&query).unwrap();
                broker.accept_receipt(receipt).is_ok()
            })),
            Act::GiveUp => Some(broker.abandon_unknown(attempt).is_ok()),
        };
        self.jobs[at] = Some(job);
        done
    }
}

fn vote(session: &mut ObservedSession, word: Word, now: ElapsedTick) {
    let verdicts = match word {
        Word::Yes => [Verdict::Allow; 2],
        Word::No => [Verdict::Allow, Verdict::Hold],
        Word::Stop => [Verdict::Hold; 2],
    };
    let votes = || fixture::MEMBERS.into_iter().zip(verdicts);
    for (member, verdict) in votes() {
        let sealed = session.commitment(member, verdict, &fixture::salt(member));
        session.commit(member, sealed.unwrap(), now).unwrap();
    }
    session.open_reveals(now).unwrap();
    for (member, verdict) in votes() {
        let salt = fixture::salt(member);
        session.reveal(member, verdict, &salt, now).unwrap();
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Count {
    steps: u64,
    done: u64,
    /// Not done, and the service was really asked.
    refused: u64,
    sent: u64,
}

impl Count {
    fn add(&mut self, step: &Step, event: Event, reply: Reply) {
        self.steps += 1;
        self.done += u64::from(reply == Reply::Done);
        self.refused += u64::from(reply == Reply::Refused);
        self.sent += u64::from(step.done && matches!(event, Event::To(_, Act::Send)));
    }

    fn merge(&mut self, other: &Self) {
        self.steps += other.steps;
        self.done += other.done;
        self.refused += other.refused;
        self.sent += other.sent;
    }
}

/// Ask the service for every event at this point.
fn compare(map: &Map, at: usize, count: &mut Count) {
    let world = &map.points[at].world;
    let way = map.way_to(at);
    let rules = Rules::right(map.limits);
    let mut unchanged: Option<Service> = None;
    for event in &map.events {
        let Some(step) = rules.step(world, *event) else {
            continue;
        };
        let mut service = unchanged.take().unwrap_or_else(|| {
            let service = Service::after(map.limits, &way);
            assert_eq!(service.seen(), world.seen(), "after {way:?}");
            service
        });
        let before = service.broker.inspect();
        let reply = service.ask(*event);
        assert_eq!(
            reply == Reply::Done,
            step.done,
            "{event:?} after {way:?}: {reply:?}"
        );
        assert_eq!(service.seen(), step.after.seen(), "{event:?} after {way:?}");
        if !step.done {
            assert_eq!(service.broker.inspect(), before, "{event:?} after {way:?}");
        }
        count.add(&step, *event, reply);
        if step.after == *world {
            unchanged = Some(service);
        }
    }
}

fn compare_all(name: &str, limits: Limits) -> (usize, Count) {
    let began = std::time::Instant::now();
    let map = Map::new(limits);
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let counts: Vec<Count> = std::thread::scope(|scope| {
        let work = || {
            let mut count = Count::default();
            loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                if at >= map.points.len() {
                    return count;
                }
                compare(&map, at, &mut count);
            }
        };
        let running: Vec<_> = (0..threads.min(4)).map(|_| scope.spawn(work)).collect();
        let ended = running.into_iter().map(|thread| thread.join().unwrap());
        ended.collect()
    });
    let mut all = Count::default();
    for count in &counts {
        all.merge(count);
    }
    let longest = (0..map.points.len()).map(|at| map.way_to(at).len()).max();
    println!(
        "{{\"schema\":\"fa.every-order/1\",\"world\":\"{name}\",\"points\":{},\"events\":{},\"done\":{},\"refused\":{},\"sent\":{},\"longest_way\":{},\"ms\":{}}}",
        map.points.len(),
        all.steps,
        all.done,
        all.refused,
        all.sent,
        longest.unwrap_or(0),
        began.elapsed().as_millis()
    );
    (map.points.len(), all)
}

#[test]
fn every_order_around_one_action() {
    let (points, count) = compare_all("one action", ONE_ACTION);
    assert_eq!(points, POINTS_ONE_ACTION);
    assert_eq!(count.steps, STEPS_ONE_ACTION);
    assert!(count.sent > 0);
}

#[test]
fn every_order_around_two_actions_with_units_for_one() {
    let (points, count) = compare_all("one share for two", ONE_SHARE_FOR_TWO);
    assert_eq!(points, POINTS_ONE_SHARE);
    assert_eq!(count.steps, STEPS_ONE_SHARE);
    assert!(count.sent > 0);
}

#[test]
fn every_order_around_two_actions_with_place_for_one() {
    let (points, count) = compare_all("one place for two", ONE_PLACE_FOR_TWO);
    assert_eq!(points, POINTS_ONE_PLACE);
    assert_eq!(count.steps, STEPS_ONE_PLACE);
    assert!(count.sent > 0);
}

/// splitmix64
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// If everything were equally likely, few lives would get as far as sending.
    fn event(&mut self, events: &[Event], rarity: u64) -> Event {
        loop {
            let event = events[(self.next() % events.len() as u64) as usize];
            let helps = matches!(
                event,
                Event::To(
                    _,
                    Act::Propose
                        | Act::Begin(_)
                        | Act::End(_, Word::Yes)
                        | Act::Authorize
                        | Act::AskThePerson
                        | Act::PersonSaysYes
                        | Act::Send
                        | Act::Arrive
                        | Act::Learn
                )
            );
            if helps || self.next().is_multiple_of(rarity) {
                return event;
            }
        }
    }
}

/// Here one service lives through everything. If it kept something hidden from an
/// earlier event, its later answers would differ from the rules. Returns how often the
/// world changed, and whether a text was published.
fn live(life: u64, events: &[Event], count: &mut Count) -> (u64, bool) {
    let rules = Rules::right(LONG_LIVES);
    let mut random = Random(life);
    let rarity = if life.is_multiple_of(2) { 20 } else { 80 };
    let mut world = World::new(LONG_LIVES);
    let mut service = Service::new(LONG_LIVES);
    let mut changes = 0;
    for turn in 0..1_000 {
        let event = random.event(events, rarity);
        let Some(step) = rules.step(&world, event) else {
            continue;
        };
        let before = (!step.done).then(|| service.broker.inspect());
        let reply = service.ask(event);
        let place = || format!("life {life}, turn {turn}, {event:?}: {reply:?}");
        assert_eq!(reply == Reply::Done, step.done, "{}", place());
        assert_eq!(service.seen(), step.after.seen(), "{}", place());
        if let Some(before) = before {
            assert_eq!(service.broker.inspect(), before, "{}", place());
        }
        count.add(&step, event, reply);
        changes += u64::from(step.after != world);
        world = step.after;
    }
    (changes, world.written().is_some())
}

#[test]
fn long_random_lives_leave_nothing_hidden() {
    let events = events(LONG_LIVES);
    let (mut all, mut longest, mut published) = (Count::default(), 0, 0);
    std::thread::scope(|scope| {
        let events = &events;
        let some = move |first| {
            let mut count = Count::default();
            let lives = (first..2_000).step_by(4);
            let ends: Vec<_> = lives.map(|life| live(life, events, &mut count)).collect();
            (count, ends)
        };
        let running: Vec<_> = (0..4)
            .map(|first| scope.spawn(move || some(first)))
            .collect();
        for thread in running {
            let (count, ends) = thread.join().unwrap();
            all.merge(&count);
            for (changes, written) in ends {
                longest = longest.max(changes);
                published += u64::from(written);
            }
        }
    });
    println!(
        "{{\"schema\":\"fa.every-order-lives/1\",\"lives\":2000,\"events\":{},\"done\":{},\"refused\":{},\"sent\":{},\"published\":{published},\"longest_life\":{longest}}}",
        all.steps, all.done, all.refused, all.sent
    );
    assert_eq!(all.steps, EVENTS_LONG_LIVES);
    assert_eq!(all.sent, SENT_LONG_LIVES);
}

/// What must hold whatever the single rules say, read off the way to each point.
#[test]
fn nothing_is_sent_without_both_yeses_and_nothing_paid_comes_back_without_proof() {
    for limits in [ONE_ACTION, ONE_SHARE_FOR_TWO, ONE_PLACE_FOR_TWO] {
        let map = Map::new(limits);
        let rules = Rules::right(limits);
        for (at, point) in map.points.iter().enumerate() {
            let world = &point.world;
            assert_eq!(world.free + world.held() + world.paid(), limits.units);
            let way = map.way_to(at);
            for event in &map.events {
                let Some(step) = rules.step(world, *event).filter(|step| step.done) else {
                    continue;
                };
                let after = &step.after;
                if world.stopped {
                    assert!(after.stopped);
                    assert!(after.held() == 0 && after.paid() <= world.paid());
                }
                let both = world.requests.iter().zip(&after.requests);
                for (before, after) in both {
                    let (Some(before), Some(after)) = (before, after) else {
                        continue;
                    };
                    if before.landed.is_some() {
                        assert_eq!(before.landed, after.landed);
                    }
                    if before.stage.paid() && !after.stage.paid() {
                        assert!(after.landed.is_some_and(|landed| landed != Landed::Written));
                    }
                }
                if let Event::To(at, Act::Send) = event {
                    sent_with_both(&way, *at);
                }
            }
        }
    }
}

/// The last thing that the judges and the person said about it was yes, the judges
/// first, and nothing that they had read has changed since.
fn sent_with_both(way: &[Event], at: usize) {
    let last = |wanted: &dyn Fn(Act) -> bool| {
        way.iter()
            .rposition(|event| matches!(event, Event::To(to, act) if *to == at && wanted(*act)))
    };
    let judges = last(&|act| matches!(act, Act::End(_, Word::Yes))).expect("the judges' yes");
    let person = last(&|act| act == Act::PersonSaysYes).expect("the person's yes");
    assert!(judges < person, "{way:?}");
    let against = last(&|act| {
        matches!(
            act,
            Act::End(_, Word::No | Word::Stop) | Act::NewEvidence | Act::NoEvidence | Act::Cancel
        )
    });
    assert!(against.is_none_or(|against| against < judges), "{way:?}");
    let taken_back = last(&|act| act == Act::PersonTakesItBack);
    assert!(
        taken_back.is_none_or(|taken_back| taken_back < person),
        "{way:?}"
    );
}

#[test]
fn every_wrong_rule_would_have_been_noticed() {
    let mut noticed = [0_u64; MISTAKES.len()];
    for limits in [ONE_ACTION, ONE_SHARE_FOR_TWO, ONE_PLACE_FOR_TWO] {
        let map = Map::new(limits);
        let right = Rules::right(limits);
        for point in &map.points {
            for event in &map.events {
                let expected = right.step(&point.world, *event);
                if expected.is_none() {
                    continue;
                }
                for (mistake, count) in MISTAKES.into_iter().zip(&mut noticed) {
                    let wrong = Rules {
                        limits,
                        mistake: Some(mistake),
                    };
                    *count += u64::from(wrong.step(&point.world, *event) != expected);
                }
            }
        }
    }
    for (mistake, count) in MISTAKES.into_iter().zip(noticed) {
        println!(
            "{{\"schema\":\"fa.every-order-mistakes/1\",\"mistake\":\"{mistake:?}\",\"noticed\":{count}}}"
        );
        assert!(count > 0, "{mistake:?}");
    }
}
