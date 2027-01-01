//! What the store pays so that a crash cannot lose or repeat an action (FA-006).
//!
//! Every accepted change writes the whole history into a new file and puts it in the
//! place of the old one. The sizes below are worked out from the format, not read off a
//! run. Times are printed and not checked, because they belong to one disk:
//! `cargo test --test file_delivery_costs -- --nocapture`.
#![cfg(unix)]
#[path = "support/file_delivery.rs"]
mod fixture;
use fa_reference::action::consequence::delivery::persistent::*;
use fa_reference::action::{ActionState, ElapsedTick};
use fa_reference::round::Verdict;
use fixture::*;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// At most the 16 units the fixture asks for: one unit per byte.
const PAYLOAD: &[u8] = b"costed action";

// Bytes that one change adds to the history, with the fixture's small snapshot.
const TIME: u64 = 13;
const PROPOSE: u64 = 153 + PAYLOAD.len() as u64;
const REVIEW: u64 = 164;
const AUTHORIZE: u64 = 40;
const DISPATCH: u64 = 40;
const PUBLISH: u64 = 13;
const RECONCILE: u64 = 13;
const FENCE: u64 = 5;

/// Which file holds the history, and how long it is.
fn history(root: &Directory) -> (u64, u64) {
    let file = std::fs::metadata(root.store().join("delivery.bin")).unwrap();
    (file.ino(), file.len())
}

/// Watches the history file from outside and adds up what was written.
struct Meter<'a> {
    root: &'a Directory,
    last: (u64, u64),
    written: u64,
}
impl<'a> Meter<'a> {
    fn new(root: &'a Directory) -> Self {
        Self {
            root,
            last: history(root),
            written: 0,
        }
    }
    fn accepted(&mut self, name: &str, added: u64) {
        let now = history(self.root);
        assert_ne!(now.0, self.last.0, "{name} must write a new file");
        assert_eq!(now.1, self.last.1 + added, "{name} adds {added} bytes");
        self.written += now.1;
        self.last = now;
    }
    fn untouched(&self, name: &str) {
        assert_eq!(history(self.root), self.last, "{name} must write nothing");
    }
}

#[test]
fn one_action_writes_the_history_six_times_and_a_refusal_writes_nothing() {
    let root = Directory::new();
    let mut host = create(&root);
    let mut meter = Meter::new(&root);
    let start = meter.last.1;

    let action = host
        .propose(host.revision(), 1, spec(&host, PAYLOAD), snapshot())
        .unwrap();
    meter.accepted("the proposal", PROPOSE);
    host.review(host.revision(), review(1, 101, Verdict::Allow))
        .unwrap();
    meter.accepted("the review", REVIEW);
    let permit = host.authorize(host.revision(), 1, snapshot()).unwrap();
    meter.accepted("the permission", AUTHORIZE);
    host.dispatch(host.revision(), &permit, &action, snapshot())
        .unwrap();
    meter.accepted("the dispatch", DISPATCH);
    host.publish(host.revision(), 1).unwrap();
    meter.accepted("the publication", PUBLISH);
    host.reconcile(host.revision(), 1).unwrap();
    meter.accepted("the receipt", RECONCILE);

    let sizes = [PROPOSE, REVIEW, AUTHORIZE, DISPATCH, PUBLISH, RECONCILE];
    let expected: u64 = (1..=sizes.len())
        .map(|count| start + sizes[..count].iter().sum::<u64>())
        .sum();
    assert_eq!(meter.written, expected);

    assert!(
        host.dispatch(host.revision(), &permit, &action, snapshot())
            .is_err()
    );
    meter.untouched("a permission used twice");
    assert!(
        host.observe_time(host.revision() + 1, ElapsedTick(2))
            .is_err()
    );
    meter.untouched("a change of another revision");
    host.inspect();
    FileDelivery::read_publication(root.store(), &profile()).unwrap();
    meter.untouched("reading");
}

#[test]
fn bytes_written_grow_with_the_square_of_the_history() {
    for changes in [64_u64, 256, 512] {
        let root = Directory::new();
        let mut host = create(&root);
        let mut meter = Meter::new(&root);
        let start = meter.last.1;
        let mut times: Vec<Duration> = Vec::new();
        for tick in 2..changes + 2 {
            let begun = Instant::now();
            host.observe_time(host.revision(), ElapsedTick(tick))
                .unwrap();
            times.push(begun.elapsed());
            meter.accepted("a change", TIME);
        }
        assert_eq!(
            meter.written,
            changes * start + TIME * changes * (changes + 1) / 2
        );
        let written = meter.written;
        drop(host);

        let begun = Instant::now();
        let host = FileDelivery::open(root.store(), profile()).unwrap();
        let reopened = begun.elapsed();
        meter.accepted("reopening", FENCE);
        assert_eq!(host.revision(), changes + 2);
        assert!(!host.clock_ready());

        times.sort();
        println!(
            "{changes} changes: history {} bytes, written {written} bytes, one change {:?} \
             (median) to {:?} (slowest), reopening {reopened:?}",
            meter.last.1,
            times[times.len() / 2],
            times[times.len() - 1]
        );
    }
}

const CHILD_ROOT: &str = "FA_FILE_DELIVERY_COSTS_ROOT";
const FULL_DISK: &str = "FA_FILE_DELIVERY_COSTS_FULL_DISK";

/// Does its work only as the child of the next test, which limits how long a file may be.
///
/// With `FULL_DISK` set it expects a full disk instead. That needs a tiny file system of
/// its own, which a test may not create everywhere. By hand, with the built test in `$TEST`:
///
/// ```text
/// docker run --rm --network none --tmpfs /small:size=16k,mode=0700 -v "$TEST":/test:ro \
///   -e FA_FILE_DELIVERY_COSTS_ROOT=/small -e FA_FILE_DELIVERY_COSTS_FULL_DISK=1 \
///   archlinux /test --exact owner_with_a_file_size_limit --nocapture
/// ```
#[test]
fn owner_with_a_file_size_limit() {
    let Some(root) = std::env::var_os(CHILD_ROOT) else {
        return;
    };
    let full_disk = std::env::var_os(FULL_DISK).is_some();
    let root = std::path::PathBuf::from(root);
    let mut host = FileDelivery::create(root.join("publication"), profile()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    dispatched(&mut host, 1, PAYLOAD);
    let (before, error) = loop {
        let before = host.inspect();
        assert!(before.revision < 1000, "the limit does not apply");
        if let Err(error) = host.observe_time(host.revision(), ElapsedTick(1)) {
            break (before, error);
        }
    };
    assert_eq!(
        error,
        JournalError::Io(JournalFailure {
            operation: JournalIo::Write,
            kind: if full_disk {
                std::io::ErrorKind::StorageFull
            } else {
                std::io::ErrorKind::FileTooLarge
            },
            replacement_may_be_visible: false,
        })
    );
    assert_eq!(host.inspect(), before);
    assert_eq!(
        host.publish(host.revision(), 1).unwrap_err(),
        JournalError::Unavailable
    );
    if full_disk {
        drop(host);
        let seen = FileDelivery::read_publication(root.join("publication"), &profile()).unwrap();
        assert_eq!(seen.revision, before.revision);
        assert_eq!(seen.control.ledger.charged, 16);
        println!("full disk: {} changes were stored", before.revision);
        return;
    }
    std::fs::write(root.join("acknowledged"), before.revision.to_string()).unwrap();
}

/// The operating system itself stops the write halfway, as it does on a full disk.
#[test]
fn a_write_that_stops_halfway_loses_no_acknowledged_change_and_frees_no_charge() {
    let root = Directory::new();
    let child = Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 8; exec \"$@\"", "sh"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "owner_with_a_file_size_limit", "--nocapture"])
        .env(CHILD_ROOT, &root.0)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    let acknowledged: u64 = std::fs::read_to_string(root.0.join("acknowledged"))
        .unwrap()
        .parse()
        .unwrap();
    let pending = root.store().join("delivery.pending");
    let half = std::fs::metadata(&pending).unwrap().len();
    let whole = history(&root).1;
    assert!(whole <= half && half < whole + TIME, "{whole} {half}");

    let seen = FileDelivery::read_publication(root.store(), &profile()).unwrap();
    assert_eq!(seen.revision, acknowledged);
    assert_eq!(seen.payload, b"initial");
    assert_eq!(seen.control.ledger.charged, 16);

    let mut host = FileDelivery::open(root.store(), profile()).unwrap();
    assert!(!pending.exists());
    assert_eq!(host.revision(), acknowledged + 1);
    let state = host.inspect();
    assert_eq!(state.control.ledger.stages[&1], ActionState::Unknown);
    assert_eq!(state.control.ledger.charged, 16);
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    host.seal_unexecuted(host.revision(), 1).unwrap();
    assert_eq!(host.inspect().control.ledger.available, 100);
    assert_eq!(host.inspect().executions, 0);
}

/// Nobody may mistake a history that can't be read for one that isn't there.
#[test]
fn a_history_that_cannot_be_read_opens_nothing_and_stays_as_it_was() {
    let root = Directory::new();
    let mut host = create(&root);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let revision = host.revision();
    drop(host);
    let file = root.store().join("delivery.bin");
    let whole = std::fs::read(&file).unwrap();

    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(
        std::fs::File::open(&file).is_err(),
        "this test needs a user whom file permissions stop, so not root"
    );
    let before = history(&root);
    for refused in [
        FileDelivery::open(root.store(), profile()).map(|_| ()),
        FileDelivery::read_publication(root.store(), &profile()).map(|_| ()),
    ] {
        assert!(
            matches!(
                refused,
                Err(JournalError::Io(JournalFailure {
                    kind: std::io::ErrorKind::PermissionDenied,
                    replacement_may_be_visible: false,
                    ..
                }))
            ),
            "{refused:?}"
        );
    }
    assert!(FileDelivery::create(root.store(), profile()).is_err());
    assert_eq!(history(&root), before);

    // The same file, readable again.
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), whole);
    let host = FileDelivery::open(root.store(), profile()).unwrap();
    assert_eq!(host.revision(), revision + 1);
}
