//! A helper that thinks for a long time must not use up the journal, and nothing
//! that depends on the time may become less exact because of it.
use super::super::super::BaseEvent;
use super::*;

const COMMIT_BY: u64 = 60_000;
const REVEAL_BY: u64 = 120_000;
/// The longest stretch that may go unrecorded: one thirty-second of the round.
const STEP: u64 = (REVEAL_BY - 1) / 32;

type Round = (
    FileOversight,
    FileHelperPool,
    HelperClient<UnixStream>,
    CommitteeInput,
);
fn long_round(root: &Directory) -> Round {
    let window = ReviewWindow {
        commit_by: ElapsedTick(COMMIT_BY),
        reveal_by: ElapsedTick(REVEAL_BY),
    };
    setup_within(root, window, ElapsedTick(REVEAL_BY + 1_000))
}
fn recorded(host: &FileOversight) -> u64 {
    host.inspect().control.ledger.elapsed.unwrap().0
}
fn events(host: &FileOversight) -> Vec<Event> {
    let bytes = host.store.read(host.profile.delivery.limits.bytes).unwrap();
    journal::decode(&host.profile, host.store.identity(), &bytes).unwrap()
}
/// Let the helper read the whole question, and leave it thinking about it.
fn ask(host: &mut FileOversight, pool: &mut FileHelperPool, client: &mut HelperClient<UnixStream>) {
    for _ in 0..32 {
        pool.pump(host, ElapsedTick(1)).unwrap();
        client.step().unwrap();
        if client.phase() == ClientPhase::NeedsInference {
            return;
        }
    }
    panic!("the question did not arrive");
}
fn answer(client: &mut HelperClient<UnixStream>) {
    client.respond(Verdict::Allow, b"a salt for tests").unwrap();
    for _ in 0..32 {
        if client.phase() == ClientPhase::AwaitingReveal {
            return;
        }
        client.step().unwrap();
    }
    panic!("the commitment was not sent");
}

#[test]
fn a_thinking_helper_costs_a_few_records_and_its_vote_keeps_its_exact_time() {
    let root = Directory::new();
    let (mut host, mut pool, mut client, input) = long_round(&root);
    ask(&mut host, &mut pool, &mut client);
    let before = host.revision();
    let mut now = 1;
    let mut readings = 0_u64;
    for poll in 0..4_000 {
        pool.pump_with_clock(&mut host, || {
            now += 3;
            readings += 1;
            ElapsedTick(now)
        })
        .unwrap();
        assert!(
            now - recorded(&host) < STEP,
            "poll {poll}: the clock says {now}, the journal still says {}",
            recorded(&host)
        );
    }
    let waited = host.revision() - before;
    assert_eq!(readings, 12_000);
    assert!(now < COMMIT_BY);
    assert!(
        (1..=now / STEP).contains(&waited),
        "{waited} records for {readings} readings up to {now}"
    );
    assert!(!pool.statuses()["reviewer"].committed);

    answer(&mut client);
    pool.pump_with_clock(&mut host, || {
        now += 3;
        ElapsedTick(now)
    })
    .unwrap();
    assert!(pool.statuses()["reviewer"].committed);
    let history = events(&host);
    let commit = history
        .iter()
        .position(|event| matches!(event, Event::Commit(101, ..)))
        .expect("the vote is in the journal");
    assert!(
        matches!(history[commit - 1], Event::Core(BaseEvent::Time(tick)) if tick.0 == now),
        "the vote arrived at {now}, but this time does not stand before it"
    );
    assert!(matches!(history[commit + 1], Event::OpenReveals(101)));

    while !pool.ready_to_finish() {
        client.step().unwrap();
        pool.pump_with_clock(&mut host, || {
            now += 3;
            ElapsedTick(now)
        })
        .unwrap();
        assert!(now < REVEAL_BY, "the reveal did not arrive");
    }
    // The evidence for the verdict is read next, against the recorded time.
    assert_eq!(recorded(&host), now);
    now += 3;
    pool.finish(&mut host, ElapsedTick(now), Some(&input), snapshot())
        .unwrap()
        .unwrap();
    assert_eq!(recorded(&host), now);
    let (count, disk) = canonical(&host);
    assert_eq!(count as u64, host.revision());
    assert_eq!(
        disk.broker.inspect().decisions.get(&1),
        Some(&Consequence::Continue)
    );
}

#[test]
fn a_vote_counts_until_the_last_tick_before_the_deadline_and_not_at_the_deadline() {
    for (tick, counts) in [(COMMIT_BY - 1, true), (COMMIT_BY, false)] {
        let root = Directory::new();
        let (mut host, mut pool, mut client, _input) = long_round(&root);
        ask(&mut host, &mut pool, &mut client);
        for early in [COMMIT_BY - 3, COMMIT_BY - 2] {
            pool.pump(&mut host, ElapsedTick(early)).unwrap();
        }
        assert!(
            recorded(&host) < COMMIT_BY - 2,
            "the last quiet reading was written down, so this test shows nothing"
        );
        answer(&mut client);
        pool.pump(&mut host, ElapsedTick(tick)).unwrap();
        let status = pool.statuses()["reviewer"];
        assert_eq!(status.committed, counts, "vote at {tick}: {status:?}");
        // Either way the round opened, and the journal says exactly when.
        assert_eq!(recorded(&host), tick);
        let history = events(&host);
        assert!(matches!(history.last(), Some(Event::OpenReveals(101))));
        assert_eq!(
            history
                .iter()
                .any(|event| matches!(event, Event::Commit(101, ..))),
            counts
        );
    }
}

#[test]
fn a_reading_that_was_not_written_down_still_may_not_run_backwards() {
    for by_poll in [false, true] {
        let root = Directory::new();
        let (mut host, mut pool, mut client, _input) = long_round(&root);
        ask(&mut host, &mut pool, &mut client);
        let before = host.revision();
        pool.pump(&mut host, ElapsedTick(1_000)).unwrap();
        pool.observe(&mut host, ElapsedTick(1_001)).unwrap();
        pool.observe(&mut host, ElapsedTick(1_001)).unwrap();
        assert_eq!(host.revision(), before, "the journal still says tick 1");
        if by_poll {
            let failure = pool.pump(&mut host, ElapsedTick(1_000)).unwrap_err();
            assert_eq!(failure.error, Error::Stale.into());
            assert!(failure.progress.io.is_empty());
            assert!(pool.is_closed());
        } else {
            assert_eq!(
                pool.observe(&mut host, ElapsedTick(1_000)),
                Err(Error::Stale.into())
            );
            assert!(!pool.is_closed());
            pool.pump(&mut host, ElapsedTick(1_001)).unwrap();
        }
        assert_eq!(host.revision(), before);
        assert_eq!(recorded(&host), 1);
    }
}

#[test]
fn a_round_without_any_vote_ends_at_its_deadline_like_a_short_one() {
    let mut endings = Vec::new();
    for long in [false, true] {
        let root = Directory::new();
        let (mut host, mut pool, mut client, input) = if long {
            long_round(&root)
        } else {
            setup(&root)
        };
        ask(&mut host, &mut pool, &mut client);
        let (commit_by, reveal_by) = if long { (COMMIT_BY, REVEAL_BY) } else { (5, 8) };
        for tick in [commit_by - 1, commit_by, reveal_by - 1] {
            pool.pump(&mut host, ElapsedTick(tick)).unwrap();
            assert!(!pool.ready_to_finish(), "at {tick} of {reveal_by}");
        }
        pool.pump(&mut host, ElapsedTick(reveal_by)).unwrap();
        assert!(pool.ready_to_finish());
        assert_eq!(recorded(&host), reveal_by);
        let result = pool
            .finish(&mut host, ElapsedTick(reveal_by), Some(&input), snapshot())
            .unwrap()
            .map(|receipt| receipt.policy.control.decision);
        assert!(result.as_ref().map_or(true, |decision| decision.consequence
            != Consequence::Continue));
        assert_eq!(host.inspect().executions, 0);
        endings.push((result, pool.statuses()));
    }
    assert_eq!(endings[0], endings[1]);
}
