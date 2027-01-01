//! The ledger that is proven in Lean and `Rights` do the same.
//!
//! `formal/Walk.lean` takes a long random walk through the Lean model and prints
//! each request, its outcome and the whole ledger after it. These tests take the
//! same walk with the real ledger. `formal/MIRROR.md` says what is proven.

use super::{Effect, Error, Reservation, Rights, State};
use std::collections::BTreeSet;

const WALK: &str = include_str!("../tests/fixtures/ledger_walk.txt");

/// The walk uses the reservations 1 to 8.
const SLOTS: u64 = 8;

/// Every outcome that each request can have. The code of a reset has three more ways
/// to refuse, and `Rights.reset_eq` proves that none of them can be reached.
const OUTCOMES: [&str; 33] = [
    "abort Missing",
    "abort Overflow",
    "abort WrongState",
    "abort ok",
    "dispatch Binding",
    "dispatch Missing",
    "dispatch Stale",
    "dispatch WrongState",
    "dispatch ok",
    "happened Missing",
    "happened Overflow",
    "happened WrongState",
    "happened ok",
    "incident Overflow",
    "incident WrongState",
    "incident ok",
    "not-happened Missing",
    "not-happened Overflow",
    "not-happened WrongState",
    "not-happened ok",
    "put-back WrongState",
    "put-back ok",
    "reserve Duplicate",
    "reserve InvalidInput",
    "reserve Limit",
    "reserve ok",
    "revoke Overflow",
    "revoke ok",
    "unknown Missing",
    "unknown WrongState",
    "unknown ok",
    "new ok",
    "set ok",
];

#[derive(Debug)]
enum Request {
    New(u64),
    /// Four numbers that no request leads to, put there directly.
    Set([u64; 4]),
    Revoke,
    Reserve(u64, Effect),
    Dispatch(u64, Effect),
    Unknown(u64),
    Abort(u64),
    Reconcile(u64, bool),
    Reset(bool, BTreeSet<u64>),
}

type Ledger = fn(&mut Rights, &Request) -> Result<(), Error>;

fn number(word: &str) -> u64 {
    word.parse()
        .unwrap_or_else(|_| panic!("not a number: {word}"))
}

fn text(word: &str) -> String {
    let written = if word == "-" { "" } else { word };
    written.to_owned()
}

fn numbers(word: &str) -> Vec<u64> {
    if word == "-" {
        Vec::new()
    } else {
        word.split(',').map(number).collect()
    }
}

impl Request {
    fn read(words: &[&str]) -> Self {
        let effect = |words: &[&str]| Effect {
            principal: text(words[0]),
            resolved_target: text(words[1]),
            payload: numbers(words[2])
                .into_iter()
                .map(|byte| u8::try_from(byte).unwrap())
                .collect(),
            units: number(words[3]),
        };
        match words {
            ["new", total] => Self::New(number(total)),
            ["set", counters @ ..] => {
                let counters: Vec<_> = counters.iter().map(|word| number(word)).collect();
                Self::Set(counters.try_into().unwrap())
            }
            ["revoke"] => Self::Revoke,
            ["reserve", id, rest @ ..] => Self::Reserve(number(id), effect(rest)),
            ["dispatch", id, rest @ ..] => Self::Dispatch(number(id), effect(rest)),
            ["unknown", id] => Self::Unknown(number(id)),
            ["abort", id] => Self::Abort(number(id)),
            ["reconcile", id, occurred] => Self::Reconcile(number(id), *occurred == "true"),
            ["reset", incident, keep] => {
                Self::Reset(*incident == "true", numbers(keep).into_iter().collect())
            }
            _ => panic!("not a request: {words:?}"),
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::New(_) => "new",
            Self::Set(_) => "set",
            Self::Revoke => "revoke",
            Self::Reserve(..) => "reserve",
            Self::Dispatch(..) => "dispatch",
            Self::Unknown(_) => "unknown",
            Self::Abort(_) => "abort",
            Self::Reconcile(_, true) => "happened",
            Self::Reconcile(_, false) => "not-happened",
            Self::Reset(true, _) => "incident",
            Self::Reset(false, _) => "put-back",
        }
    }
}

fn real(rights: &mut Rights, request: &Request) -> Result<(), Error> {
    match request {
        Request::New(total) => {
            *rights = Rights::new(*total);
            Ok(())
        }
        Request::Set([available, spent, epoch, incidents]) => {
            rights.available = *available;
            rights.spent = *spent;
            rights.epoch = *epoch;
            rights.incident_count = *incidents;
            Ok(())
        }
        Request::Revoke => rights.revoke_epoch(),
        Request::Reserve(id, effect) => rights.reserve(*id, effect.clone()),
        Request::Dispatch(id, effect) => rights.dispatch(*id, effect),
        Request::Unknown(id) => rights.mark_unknown(*id),
        Request::Abort(id) => rights.abort_before_dispatch(*id),
        Request::Reconcile(id, occurred) => rights.reconcile(*id, *occurred),
        Request::Reset(true, keep) => rights.reset_to_checkpoint(keep),
        Request::Reset(false, keep) => rights.return_to_checkpoint(keep, false),
    }
}

fn show(rights: &Rights) -> String {
    let stages: String = (1..=SLOTS)
        .map(|id| match rights.state(id) {
            Err(_) => '-',
            Ok(State::Reserved) => 'R',
            Ok(State::Dispatched) => 'D',
            Ok(State::Unknown) => 'U',
            Ok(State::Committed) => 'C',
            Ok(State::Aborted) => 'A',
        })
        .collect();
    format!(
        "{} {} {} {} {} {stages}",
        rights.available,
        rights.spent,
        rights.epoch,
        rights.incident_count,
        rights.conserved()
    )
}

/// The first line on which the ledger does something else than the walk says.
#[derive(Debug)]
struct Difference {
    line: usize,
    request: &'static str,
    walk: String,
    ledger: String,
}

fn follow(walk: &str, ledger: Ledger) -> Result<BTreeSet<String>, Difference> {
    let mut rights = Rights::new(0);
    let mut outcomes = BTreeSet::new();
    for (index, line) in walk.lines().enumerate() {
        let (request, expected) = line.split_once(" = ").expect("a request and its outcome");
        let request = Request::read(&request.split(' ').collect::<Vec<_>>());
        let outcome = match ledger(&mut rights, &request) {
            Ok(()) => "ok".to_owned(),
            Err(error) => format!("{error:?}"),
        };
        let found = format!("{outcome} {}", show(&rights));
        if found != expected {
            return Err(Difference {
                line: index + 1,
                request: request.name(),
                walk: expected.to_owned(),
                ledger: found,
            });
        }
        outcomes.insert(format!("{} {outcome}", request.name()));
    }
    Ok(outcomes)
}

#[test]
fn the_ledger_does_what_the_proven_one_does() {
    let every: BTreeSet<String> = OUTCOMES.iter().map(ToString::to_string).collect();
    assert_eq!(follow(WALK, real).unwrap(), every);
    assert!(WALK.lines().count() > 2_000);
}

fn entry(rights: &mut Rights, id: u64) -> Option<&mut Reservation> {
    rights.reservations.get_mut(&id)
}

fn cancelling_refunds_an_unknown_effect(
    rights: &mut Rights,
    request: &Request,
) -> Result<(), Error> {
    if let Request::Abort(id) = request
        && let Some(entry) = entry(rights, *id).filter(|entry| entry.state == State::Unknown)
    {
        entry.state = State::Reserved;
    }
    real(rights, request)
}

fn a_revoked_reservation_is_sent(rights: &mut Rights, request: &Request) -> Result<(), Error> {
    if let Request::Dispatch(id, _) = request {
        let epoch = rights.epoch;
        if let Some(entry) = entry(rights, *id) {
            entry.epoch = epoch;
        }
    }
    real(rights, request)
}

/// One part of the effect is not compared with what was reserved.
fn another_effect_is_sent<const PART: u8>(
    rights: &mut Rights,
    request: &Request,
) -> Result<(), Error> {
    if let Request::Dispatch(id, effect) = request {
        let mut effect = effect.clone();
        if let Some(entry) = entry(rights, *id) {
            let reserved = entry.effect.clone();
            match PART {
                0 => effect.principal = reserved.principal,
                1 => effect.resolved_target = reserved.resolved_target,
                2 => effect.payload = reserved.payload,
                _ => effect.units = reserved.units,
            }
        }
        return real(rights, &Request::Dispatch(*id, effect));
    }
    real(rights, request)
}

fn a_second_dispatch_is_accepted(rights: &mut Rights, request: &Request) -> Result<(), Error> {
    if let Request::Dispatch(id, _) = request
        && let Some(entry) = entry(rights, *id).filter(|entry| entry.state == State::Dispatched)
    {
        entry.state = State::Reserved;
    }
    real(rights, request)
}

fn a_reset_forgets_an_unknown_effect(rights: &mut Rights, request: &Request) -> Result<(), Error> {
    if let Request::Reset(..) = request
        && rights.conserved()
    {
        for entry in rights.reservations.values_mut() {
            if entry.state == State::Unknown {
                entry.state = State::Reserved;
            }
        }
    }
    real(rights, request)
}

fn a_reset_restores_the_old_epoch(rights: &mut Rights, request: &Request) -> Result<(), Error> {
    let done = real(rights, request);
    if done.is_ok() && matches!(request, Request::Reset(..)) {
        rights.epoch = 0;
    }
    done
}

fn a_refusal_leaves_something_behind(rights: &mut Rights, request: &Request) -> Result<(), Error> {
    let done = real(rights, request);
    if let (Request::Abort(id), Err(Error::Overflow)) = (request, done) {
        entry(rights, *id).unwrap().state = State::Aborted;
    }
    done
}

/// Each of these is the real ledger with one rule of the plan broken.
#[test]
fn a_ledger_with_one_broken_rule_is_found() {
    let broken: [(Ledger, &[&str]); 10] = [
        (cancelling_refunds_an_unknown_effect, &["abort"]),
        (a_revoked_reservation_is_sent, &["dispatch"]),
        (another_effect_is_sent::<0>, &["dispatch"]),
        (another_effect_is_sent::<1>, &["dispatch"]),
        (another_effect_is_sent::<2>, &["dispatch"]),
        (another_effect_is_sent::<3>, &["dispatch"]),
        (a_second_dispatch_is_accepted, &["dispatch"]),
        (a_reset_forgets_an_unknown_effect, &["incident", "put-back"]),
        (a_reset_restores_the_old_epoch, &["incident", "put-back"]),
        (a_refusal_leaves_something_behind, &["abort"]),
    ];
    for (index, (ledger, requests)) in broken.into_iter().enumerate() {
        let difference = follow(WALK, ledger).unwrap_err();
        assert!(
            requests.contains(&difference.request),
            "{index}: {difference:?}"
        );
    }
}

#[test]
fn a_walk_with_one_other_number_is_found() {
    let lines: Vec<_> = WALK.lines().collect();
    let line = lines
        .iter()
        .position(|line| line.starts_with("abort") && line.contains(" = ok "))
        .unwrap();
    let (request, outcome) = lines[line].split_once(" = ok ").unwrap();
    let (available, rest) = outcome.split_once(' ').unwrap();
    let other = format!("ok {} {rest}", number(available) - 1);
    let changed = format!("{request} = {other}");
    let mut walk = lines.clone();
    walk[line] = &changed;
    let difference = follow(&walk.join("\n"), real).unwrap_err();
    assert_eq!(
        (difference.line, difference.walk, difference.ledger),
        (line + 1, other, format!("ok {outcome}"))
    );
}
