//! The journal names inputs that it already holds. Older journals stored them again to
//! close the vote and again to publish, and they still have to open and mean the same.
use super::super::super::super::storage;
use super::super::super::journal::{self, Event};
use super::super::super::machine::Machine;
use super::super::super::views::Supplied;
use super::*;

/// The same history as it was written before: the whole inputs at every step.
fn in_full(events: &[Event], inputs: &CommitteeInput) -> Vec<Event> {
    let whole = || Supplied::Whole(inputs.views().clone());
    events
        .iter()
        .cloned()
        .map(|event| match event {
            Event::Finish(round, Supplied::Recorded(_), snapshot) => {
                Event::Finish(round, whole(), snapshot)
            }
            Event::PublishChecked(id, Supplied::Recorded(_), snapshot, tick) => {
                Event::PublishChecked(id, whole(), snapshot, tick)
            }
            other => other,
        })
        .collect()
}

#[test]
fn a_history_with_whole_copies_opens_and_means_the_same() {
    let root = Directory::new();
    let mut r = ready(&root, profile());
    r.complete(2).unwrap();
    let older = in_full(&r.host.events, &r.inputs);
    let stored = journal::encode(&r.host.profile, r.host.store.identity(), &older).unwrap();
    let shown: usize = r
        .inputs
        .views()
        .values()
        .map(|view| view.submitted_bytes().len())
        .sum();
    let named = r.bytes();
    assert!(
        stored.len() > named.len() + 2 * shown,
        "both copies are gone: {} and {} bytes, {shown} shown",
        stored.len(),
        named.len()
    );

    let state = r.host.inspect();
    let count = r.host.events.len();
    assert_eq!(
        Machine::replay(&r.host.profile, &older)
            .unwrap()
            .snapshot(count),
        state
    );
    drop(r);
    std::fs::write(root.store().join(storage::CANONICAL), &stored).unwrap();
    let (mut opened, _) = FileOversight::open(root.store(), profile()).unwrap();
    assert_eq!(opened.inspect().executions, state.executions);
    opened
        .observe_time(opened.revision(), ElapsedTick(3))
        .unwrap();
    // What an older program wrote is never rewritten.
    assert_eq!(
        journal::encode(
            &opened.profile,
            opened.store.identity(),
            &opened.events[..count]
        )
        .unwrap(),
        stored
    );
}

#[test]
fn a_vote_is_closed_only_on_the_recorded_revision() {
    let root = Directory::new();
    let r = ready(&root, profile());
    let end = r
        .host
        .events
        .iter()
        .position(|event| matches!(event, Event::Finish(..)))
        .unwrap();
    for (later, expected) in [(0, None), (1, Some(Error::Stale))] {
        let mut events = r.host.events[..=end].to_vec();
        let Event::Finish(_, Supplied::Recorded(revision), _) = &mut events[end] else {
            panic!("the inputs of the vote are named");
        };
        *revision += later;
        assert_eq!(
            Machine::replay(&r.host.profile, &events).err(),
            expected,
            "{later}"
        );
    }
}

#[test]
fn an_effect_goes_out_only_on_the_recorded_revision() {
    let root = Directory::new();
    let mut r = ready(&root, profile());
    r.complete(2).unwrap();
    let sent = r
        .host
        .events
        .iter()
        .position(|event| matches!(event, Event::PublishChecked(..)))
        .unwrap();
    for (later, executions) in [(0, 1), (1, 0)] {
        let mut events = r.host.events.clone();
        let Event::PublishChecked(_, Supplied::Recorded(revision), ..) = &mut events[sent] else {
            panic!("the inputs of the publication are named");
        };
        *revision += later;
        let count = events.len();
        let state = Machine::replay(&r.host.profile, &events)
            .unwrap()
            .snapshot(count);
        assert_eq!(state.executions, executions, "{later}");
    }
}
