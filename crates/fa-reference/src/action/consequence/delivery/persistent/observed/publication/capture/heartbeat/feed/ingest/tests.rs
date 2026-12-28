//! When a look at the feed may stay out of the journal, and when it may not.
use super::super::super::super::deferred::storage_tests::{Directory, profile};
use super::*;
use crate::action::consequence::delivery::publication_gate::PublicationLimits;
use crate::action::consequence::delivery::publication_gate::changes::freshness::PublicationFreshnessPolicy;
use crate::action::consequence::delivery::publication_gate::changes::{
    PublicationChange, PublicationChangePolicy,
};
use crate::product_frontier::ProjectionKey;
use crate::witness::DomainProjection;
use crate::witness::refinement::RefinementBudget;
use crate::witness::refinement::index::routing::{RoutingBudget, WitnessChange};

const SOURCE: u64 = 41;
const CLOCK: u64 = 99;
const MAX_AGE: u64 = 10;

fn heartbeat(generation: u64, through: u64, tick: u64) -> PublicationHeartbeat {
    PublicationHeartbeat {
        source: SOURCE,
        clock_domain: CLOCK,
        generation,
        through,
        produced_at: ElapsedTick(tick),
    }
}
/// The window after `after`, with one notice for each entry of `notices`.
fn window(
    generation: u64,
    tick: u64,
    after: u64,
    notices: &[WitnessChange],
) -> PublicationFeedBatch {
    let through = after + notices.len() as u64;
    let records = (after + 1..)
        .zip(notices)
        .map(|(sequence, change)| PublicationChange {
            source: SOURCE,
            sequence,
            change: *change,
        })
        .collect();
    PublicationFeedBatch::new(heartbeat(generation, through, tick), after, records).unwrap()
}
const ALL: WitnessChange = WitnessChange::All;

struct Case {
    host: FileOversight,
    root: Directory,
}
impl Case {
    /// The journal holds heartbeat 1 of tick 1, and no notice so far.
    fn new() -> Self {
        let root = Directory::new();
        let (host, _) = FileOversight::create_with_publication_change_freshness(
            root.store(),
            profile(256),
            PublicationLimits {
                bindings: 8,
                validation: RefinementBudget {
                    steps: 10_000,
                    value_bytes: 1_048_576,
                },
            },
            PublicationChangePolicy {
                source: SOURCE,
                after: 0,
                lookup: RoutingBudget {
                    steps: 10_000,
                    bytes: 1_048_576,
                },
            },
            PublicationFreshnessPolicy {
                clock_domain: CLOCK,
                max_age_ticks: MAX_AGE,
            },
        )
        .unwrap();
        let mut case = Self { host, root };
        case.time(1);
        case.write(&window(1, 1, 0, &[]));
        assert!(
            !case.quiet(1),
            "a feed that was never recorded has only news"
        );
        case.record(1);
        assert!(case.counts());
        case
    }
    fn feed(&self) -> PublicationFeedFile {
        PublicationFeedFile::new(self.root.0.join("feed.bin"), SOURCE).unwrap()
    }
    fn write(&self, batch: &PublicationFeedBatch) {
        self.write_bytes(&batch.to_bytes().unwrap());
    }
    fn write_bytes(&self, bytes: &[u8]) {
        std::fs::write(self.root.0.join("feed.next"), bytes).unwrap();
        std::fs::rename(self.root.0.join("feed.next"), self.root.0.join("feed.bin")).unwrap();
    }
    fn time(&mut self, tick: u64) {
        self.host
            .observe_time(self.host.revision(), ElapsedTick(tick))
            .unwrap();
    }
    fn record(&mut self, tick: u64) {
        let feed = self.feed();
        self.host
            .refresh_publication_feed(self.host.revision(), &feed, || ElapsedTick(tick))
            .unwrap()
            .unwrap();
    }
    fn counts(&self) -> bool {
        let status = self.host.publication_change_freshness().unwrap();
        status.eligibility.is_ok()
    }
    /// The question itself never changes the journal or what is known.
    #[track_caller]
    fn quiet(&self, tick: u64) -> bool {
        let known = || {
            (
                self.host.revision(),
                self.host.publication_change_status().unwrap(),
                self.host.publication_change_freshness().unwrap(),
                std::fs::read(self.root.store().join("delivery.bin")).unwrap(),
            )
        };
        let before = known();
        let quiet = self.host.feed_has_no_news(&self.feed(), ElapsedTick(tick));
        assert!(known() == before, "the question changed something");
        assert!(self.host.storage_failure().is_none());
        quiet
    }
}

#[test]
fn a_feed_that_only_says_again_that_nothing_happened_has_no_news() {
    let mut case = Case::new();
    assert!(case.quiet(1));
    assert!(case.quiet(2));
    case.write(&window(2, 2, 0, &[]));
    assert!(case.quiet(2));
    case.write(&window(40, 9, 0, &[]));
    assert!(case.quiet(9));

    // The same after recorded notices, while the window moves on over them.
    case.write(&window(41, 9, 0, &[ALL, ALL]));
    assert!(!case.quiet(9));
    case.record(9);
    assert!(case.quiet(9));
    case.write(&window(42, 10, 1, &[ALL]));
    assert!(case.quiet(10));
    case.write(&window(43, 10, 2, &[]));
    assert!(case.quiet(10));
}

#[test]
fn every_new_notice_is_news_also_one_whose_predecessor_the_feed_has_dropped() {
    let mut case = Case::new();
    case.write(&window(2, 2, 0, &[ALL]));
    assert!(!case.quiet(2));
    case.record(2);
    assert!(case.quiet(2));

    // Notice 2 fell out of the window before anybody read it.
    case.write(&window(3, 2, 2, &[ALL]));
    assert!(!case.quiet(2));
    case.record(2);
    assert!(!case.host.publication_change_status().unwrap().complete());
    assert!(!case.quiet(2), "a gap in the record is never quiet");
    case.write(&window(4, 2, 1, &[ALL, ALL]));
    assert!(!case.quiet(2));
    case.record(2);
    assert!(case.quiet(2));
}

#[test]
fn a_feed_that_contradicts_the_record_is_never_quiet() {
    let mut case = Case::new();
    case.write(&window(5, 3, 0, &[ALL, ALL]));
    case.record(3);
    assert!(case.quiet(3));
    let other = WitnessChange::Domain {
        domain: DomainProjection::new(
            40,
            1,
            ProjectionKey {
                source: 40,
                branch: 4,
                projection: 7,
                source_epoch: 1,
            },
        ),
    };
    for (what, batch) in [
        ("an older generation", window(4, 3, 0, &[ALL, ALL])),
        ("one generation, two times", window(5, 2, 0, &[ALL, ALL])),
        ("a clock that ran backwards", window(6, 2, 0, &[ALL, ALL])),
        ("a rewritten notice", window(6, 3, 0, &[other, ALL])),
        ("a withdrawn notice", window(6, 3, 0, &[ALL])),
        ("a heartbeat from the future", window(6, 5, 0, &[ALL, ALL])),
    ] {
        case.write(&batch);
        assert!(!case.quiet(4), "{what}");
    }
    let mut elsewhere = heartbeat(6, 2, 3);
    elsewhere.clock_domain += 1;
    let records = window(6, 3, 0, &[ALL, ALL]).records().to_vec();
    case.write(&PublicationFeedBatch::new(elsewhere, 0, records).unwrap());
    assert!(!case.quiet(4), "another clock");

    case.write(&window(6, 4, 0, &[ALL, ALL]));
    assert!(case.quiet(4), "the same feed without a contradiction");
}

#[test]
fn a_feed_that_cannot_be_read_is_never_quiet() {
    let case = Case::new();
    let good = window(2, 2, 0, &[]);
    let bytes = good.to_bytes().unwrap();
    case.write_bytes(&bytes[..bytes.len() - 1]);
    assert!(!case.quiet(2));
    case.write_bytes(b"");
    assert!(!case.quiet(2));
    std::fs::remove_file(case.root.0.join("feed.bin")).unwrap();
    assert!(!case.quiet(2));
    case.write(&good);
    assert!(case.quiet(2));
}

#[test]
fn a_quiet_look_never_makes_an_old_heartbeat_count_longer() {
    let mut case = Case::new();
    // Quiet looks up to the last tick, although the feed itself is up to date.
    case.write(&window(2, 5, 0, &[]));
    assert!(case.quiet(5));
    assert!(case.quiet(MAX_AGE));
    case.time(1 + MAX_AGE);
    assert!(!case.counts(), "only the recorded heartbeat counts");
    // From here on the newer one is news, because it would count again.
    assert!(!case.quiet(1 + MAX_AGE));
    case.record(1 + MAX_AGE);
    assert!(case.counts());

    // A producer that has gone silent: once that is on record, it is no news.
    case.time(5 + MAX_AGE);
    assert!(!case.counts());
    assert!(case.quiet(5 + MAX_AGE));
    // Another heartbeat that is out of date as well has to be recorded.
    case.write(&window(3, 6, 0, &[]));
    assert!(!case.quiet(6 + MAX_AGE));
}

#[test]
fn a_feed_that_does_not_count_for_another_reason_is_read_on_the_record_again() {
    let mut case = Case::new();
    assert!(case.quiet(2));
    case.host
        .publication_changes_unavailable(case.host.revision(), SOURCE)
        .unwrap();
    assert!(!case.quiet(2), "the last read was begun and never finished");
    case.record(2);
    assert!(case.quiet(2));

    // A restart fences what was seen before it.
    let Case { host, root } = case;
    let (kept, through) = (
        host.revision(),
        host.publication_change_status().unwrap().through,
    );
    drop(host);
    let (host, _) = FileOversight::open(root.store(), profile(256)).unwrap();
    let mut case = Case { host, root };
    assert!(case.host.revision() > kept);
    let status = case.host.publication_change_status().unwrap();
    assert_eq!(status.through, through);
    assert!(!case.quiet(2));
    case.record(2);
    assert!(case.quiet(2));
}
