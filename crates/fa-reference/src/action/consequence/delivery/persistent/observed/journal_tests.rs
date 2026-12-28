//! The kept image must give the full encoder's bytes, and its refusals too.
//! `encode_next` compares the two in every other unit test that stores an event.
use super::super::super::recovery_capacity::RecoveryReserve;
use super::*;
use std::cell::RefCell;

fn time(tick: u64) -> Event {
    Event::Core(BaseEvent::Time(ElapsedTick(tick)))
}

fn cancel(attempt: u64) -> Event {
    Event::Core(BaseEvent::Cancel(attempt))
}

#[test]
fn a_long_history_encodes_each_event_a_fixed_number_of_times() {
    let (profile, place) = (profile(), Path::new("/journal"));
    let kept = RefCell::new(None);
    let mut events = Vec::new();
    let before = journal::ENCODED.get();
    for tick in 0..300 {
        let next = if tick % 3 == 0 {
            cancel(tick + 1)
        } else {
            time(tick)
        };
        let bytes = journal::append(&profile, place, &events, &next, &kept).unwrap();
        events.push(next);
        if tick % 50 == 0 {
            let counted = journal::ENCODED.get();
            assert_eq!(bytes, journal::encode(&profile, place, &events).unwrap());
            journal::ENCODED.set(counted);
        }
    }
    // As the next event, as the newest one, and to be kept: 300 + 299 + 298.
    // Encoding all of them again for each new event would take 45,150.
    assert_eq!(journal::ENCODED.get() - before, 897);
    let last = journal::append(&profile, place, &events, &time(300), &kept).unwrap();
    events.push(time(300));
    assert_eq!(last, journal::encode(&profile, place, &events).unwrap());
    let read = journal::decode(&profile, place, &last).unwrap();
    assert_eq!(read.len(), 301);
}

#[test]
fn a_refused_event_leaves_no_trace_in_the_next_one() {
    let place = Path::new("/journal");
    let mut profile = profile();
    let limits = &mut profile.delivery.limits;
    limits.events = 8;
    let reserve = RecoveryReserve::terminal();
    let kept = RefCell::new(None);
    let mut events = vec![Event::Core(BaseEvent::ReserveRecovery(reserve))];
    for tick in 1..5 {
        journal::append(&profile, place, &events, &time(tick), &kept).unwrap();
        events.push(time(tick));
    }
    // Five of eight are used, and the last three are only for a recovery.
    let fence = Event::Core(BaseEvent::Fence);
    for _ in 0..2 {
        assert_eq!(
            journal::append(&profile, place, &events, &cancel(1), &kept),
            Err(Error::Limit)
        );
        assert_eq!(
            journal::append(&profile, place, &events, &fence, &kept),
            journal::encode_appended(&profile, place, &events, &fence)
        );
    }
    // A second reserve is refused by what the earlier events left behind.
    let again = Event::Core(BaseEvent::ReserveRecovery(reserve));
    assert_eq!(
        journal::append(&profile, place, &events, &again, &kept),
        Err(Error::Duplicate)
    );
    for _ in 0..3 {
        journal::append(&profile, place, &events, &fence, &kept).unwrap();
        events.push(Event::Core(BaseEvent::Fence));
    }
    assert_eq!(
        journal::append(&profile, place, &events, &fence, &kept),
        Err(Error::Limit)
    );
}

#[test]
fn a_newest_event_that_was_altered_in_memory_is_not_kept() {
    let (profile, place) = (profile(), Path::new("/journal"));
    let kept = RefCell::new(None);
    let mut events: Vec<Event> = (1..6).map(time).collect();
    let next = time(9);
    let right = journal::append(&profile, place, &events, &next, &kept).unwrap();
    // The owner refuses this one when it replays its history.
    events[4] = time(99);
    let altered = journal::append(&profile, place, &events, &next, &kept).unwrap();
    assert_ne!(altered, right);
    events[4] = time(5);
    assert_eq!(
        journal::append(&profile, place, &events, &next, &kept).unwrap(),
        right
    );
}

#[test]
fn another_folder_or_profile_or_a_shorter_history_starts_over() {
    let (first, place) = (profile(), Path::new("/journal"));
    let kept = RefCell::new(None);
    let events: Vec<Event> = (1..6).map(time).collect();
    let next = time(9);
    let filled = |kept: &RefCell<Option<journal::Image>>| {
        journal::append(&first, place, &events, &next, kept).unwrap()
    };
    let original = filled(&kept);

    let moved = Path::new("/another");
    let bytes = journal::append(&first, moved, &events, &next, &kept).unwrap();
    assert_ne!(bytes, original);
    assert_eq!(
        bytes,
        journal::encode_appended(&first, moved, &events, &next).unwrap()
    );

    filled(&kept);
    let mut second = profile();
    second.human.reviewer_id += 1;
    let bytes = journal::append(&second, place, &events, &next, &kept).unwrap();
    assert_ne!(bytes, original);
    assert_eq!(
        bytes,
        journal::encode_appended(&second, place, &events, &next).unwrap()
    );

    filled(&kept);
    let shorter = [time(7)];
    assert_eq!(
        journal::append(&first, place, &shorter, &next, &kept).unwrap(),
        journal::encode_appended(&first, place, &shorter, &next).unwrap()
    );
}

#[test]
fn a_real_owner_reopens_from_bytes_that_the_kept_image_wrote() {
    let root = Directory::new();
    let (mut host, _) = FileOversight::create(root.store(), profile()).unwrap();
    for tick in 1..40 {
        host.observe_time(host.revision(), ElapsedTick(tick))
            .unwrap();
    }
    let stored = std::fs::read(root.store().join(storage::CANONICAL)).unwrap();
    assert_eq!(
        stored,
        journal::encode(&host.profile, host.store.identity(), &host.events).unwrap()
    );
    drop(host);
    let (host, _) = FileOversight::open(root.store(), profile()).unwrap();
    // The reopening fence is one more event.
    assert_eq!(host.revision(), 40);
}

#[test]
fn a_journal_of_the_version_before_is_refused_by_name_and_left_as_it_was() {
    let root = Directory::new();
    let (mut host, _) = FileOversight::create(root.store(), profile()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    drop(host);
    let path = root.store().join(storage::CANONICAL);
    let current = std::fs::read(&path).unwrap();
    let files = || std::fs::read_dir(root.store()).unwrap().count();
    let before = files();
    // The first eight bytes name the format. Version 1 held seals of 8 bytes.
    for (version, error) in [(1, Error::OldFormat), (3, Error::Binding)] {
        let mut other = current.clone();
        assert_eq!(other[7], 2);
        other[7] = version;
        std::fs::write(&path, &other).unwrap();
        assert_eq!(
            FileOversight::open(root.store(), profile()).err(),
            Some(JournalError::Contract(error))
        );
        assert_eq!(
            FileOversight::read_publication(root.store(), &profile()).err(),
            Some(JournalError::Contract(error))
        );
        assert_eq!(std::fs::read(&path).unwrap(), other);
        assert_eq!(files(), before);
    }
    std::fs::write(&path, &current).unwrap();
    assert!(FileOversight::open(root.store(), profile()).is_ok());
}
