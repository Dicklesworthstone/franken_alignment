use super::super::super::changes::{FileSituationChangesBasis, FileSituationChangesPage};
use super::*;

fn anchored(root: &Root, anchor: &FileHistoryAnchor) -> FileSituationReplay {
    FileOversight::begin_read_situation(root.store(), &profile(), Some(anchor)).unwrap()
}
fn comparison(inputs: Vec<(u64, Option<FileSituationReplay>)>) -> FileSituationFleetChangesReplay {
    FileSituationFleetChangesReplay::new(inputs, FileSituationFleetLimits::default()).unwrap()
}
fn observed(
    page: &FileSituationFleetChangesPage,
) -> (&FileSituationChangesPage, FileSituationChangesBasis) {
    match &page.observation {
        Knowledge::Known { value, basis } => (value, *basis),
        _ => panic!("complete independently anchored comparison"),
    }
}

#[test]
fn fleet_changes_keep_independent_cuts_and_unknown_liabilities_without_fabricating_baselines() {
    let a = Root::new();
    let (mut first, _) = create(&a);
    propose(&mut first, 2, true);
    let aa = first.history_anchor().unwrap();
    propose(&mut first, 4, true);
    let b = Root::new();
    let (mut second, reviewer) = create(&b);
    dispatch(&mut second, &reviewer, 9);
    let ba = second.history_anchor().unwrap();
    second.fence(second.revision()).unwrap();
    let c = Root::new();
    let (empty, _) = FileOversight::create(c.store(), profile()).unwrap();
    let ca = empty.history_anchor().unwrap();
    let d = Root::new();
    let (_unanchored, _) = create(&d);
    let before = (
        a.files(),
        b.files(),
        c.files(),
        d.files(),
        first.inspect(),
        second.inspect(),
    );
    let report = comparison(vec![
        (1, Some(anchored(&a, &aa))),
        (2, Some(anchored(&b, &ba))),
        (3, Some(anchored(&c, &ca))),
        (4, Some(reader(&d))),
    ])
    .complete()
    .unwrap();
    assert_eq!(
        report.coverage(),
        FileSituationFleetCoverage {
            declared_members: 4,
            known_members: 3,
            unknown_members: 1
        }
    );
    let missing = report.page(None, 1).unwrap();
    assert_eq!(missing.member, 4);
    assert_eq!(
        missing.failure,
        Some(FileSituationReadFailure::InputUnavailable)
    );
    assert!(matches!(missing.observation, Knowledge::Unknown { .. }));
    let unresolved = report.page(missing.next.as_ref(), 1).unwrap();
    assert_eq!(unresolved.member, 2);
    let (changed, basis) = observed(&unresolved);
    assert_eq!(basis.before.journal_revision, ba.revision());
    assert_eq!(basis.after.journal_revision, second.revision());
    assert_eq!(
        changed.changes[0].before.unwrap().stage,
        ActionState::Dispatching
    );
    assert_eq!(
        changed.changes[0].after.unwrap().stage,
        ActionState::Unknown
    );
    assert_eq!(
        (
            changed.before_summary.charged_units,
            changed.after_summary.charged_units
        ),
        (16, 16)
    );
    assert_eq!(changed.after_summary.unresolved_attempts, 1);
    let added = report.page(unresolved.next.as_ref(), 1).unwrap();
    assert_eq!(added.member, 1);
    let (changed, basis) = observed(&added);
    assert_eq!(basis.before.journal_revision, aa.revision());
    assert_eq!(basis.after.journal_revision, first.revision());
    assert_eq!(changed.changed_attempts, 1);
    assert_eq!(changed.before_summary.attempts, 1);
    assert_eq!(changed.after_summary.attempts, 2);
    assert_eq!(changed.changes[0].before, None);
    assert_eq!(changed.changes[0].after.unwrap().attempt, 4);
    let unchanged = report.page(added.next.as_ref(), 1).unwrap();
    assert_eq!(unchanged.member, 3);
    assert!(unchanged.next.is_none());
    let (changed, basis) = observed(&unchanged);
    assert!(changed.changes.is_empty());
    assert!(changed.enumeration_complete);
    assert_eq!(basis.before, basis.after);
    assert_eq!(basis.before.anchored_through, Some(0));
    assert_eq!(changed.before_summary.available_units, 100);
    assert_eq!(
        before,
        (
            a.files(),
            b.files(),
            c.files(),
            d.files(),
            first.inspect(),
            second.inspect()
        )
    );
}

#[test]
fn fleet_comparisons_share_one_event_allowance_and_round_robin_through_each_anchor() {
    let a = Root::new();
    let (mut slow, _) = create(&a);
    let aa = slow.history_anchor().unwrap();
    for tick in 2..=9 {
        slow.observe_time(slow.revision(), ElapsedTick(tick))
            .unwrap();
    }
    let b = Root::new();
    let (fast, _) = create(&b);
    let ba = fast.history_anchor().unwrap();
    let events = slow.events.len() + fast.events.len();
    let inputs = || vec![(1, Some(anchored(&a, &aa))), (2, Some(anchored(&b, &ba)))];
    let limits = FileSituationFleetLimits { members: 2, events };
    assert_eq!(
        FileSituationFleetChangesReplay::new(
            inputs(),
            FileSituationFleetLimits {
                events: events - 1,
                ..limits
            }
        )
        .err(),
        Some(Error::Limit.into())
    );
    let mut replay = FileSituationFleetChangesReplay::new(inputs(), limits).unwrap();
    assert_eq!(replay.progress().admitted_events, events);
    let start = replay.progress();
    assert_eq!(replay.advance(0).unwrap(), start);
    assert_eq!(replay.advance(65), Err(Error::Limit.into()));
    assert_eq!(replay.progress(), start);
    replay.advance(1).unwrap();
    let progress = replay.advance(1).unwrap();
    assert_eq!(
        (
            progress.attempted_events,
            progress.checked_events,
            progress.known_members
        ),
        (2, 2, 1)
    );
    while replay.progress().status == FileSituationFleetReplayStatus::Reading {
        replay.advance(1).unwrap();
    }
    assert_eq!(replay.progress().checked_events, events);
    assert_eq!(replay.progress().attempted_events, events);
    let report = replay.finish().unwrap();
    assert!(report.coverage().all_members_known());
    let first = report.page(None, 1).unwrap();
    let (changed, basis) = observed(&first);
    assert!(changed.changes.is_empty());
    assert_eq!(basis.before.recorded_at, Some(ElapsedTick(1)));
    assert_eq!(basis.after.recorded_at, Some(ElapsedTick(9)));
    for cut in 0..events {
        let mut replay = FileSituationFleetChangesReplay::new(inputs(), limits).unwrap();
        for _ in 0..cut {
            replay.advance(1).unwrap();
        }
        assert_eq!(replay.finish().err(), Some(Error::Incomplete.into()));
    }
}

#[test]
fn invalid_suffix_retires_the_member_without_exporting_its_valid_anchor_prefix() {
    let bad = Root::new();
    let (mut host, _) = create(&bad);
    propose(&mut host, 2, true);
    let anchor = host.history_anchor().unwrap();
    let mut events = host.events.clone();
    events.push(Event::Core(BaseEvent::Publish(999)));
    fs::write(
        host.store.identity().join(storage::CANONICAL),
        journal::encode(&profile(), host.store.identity(), &events).unwrap(),
    )
    .unwrap();
    let good = Root::new();
    let (other, _) = create(&good);
    let independent = other.history_anchor().unwrap();
    let before = (bad.files(), good.files());
    let mut replay = comparison(vec![
        (1, Some(anchored(&bad, &anchor))),
        (2, Some(anchored(&good, &independent))),
    ]);
    while replay.progress().status == FileSituationFleetReplayStatus::Reading {
        replay.advance(1).unwrap();
    }
    assert_eq!(
        replay.progress().attempted_events,
        replay.progress().checked_events + 1
    );
    let report = replay.finish().unwrap();
    let first = report.page(None, 64).unwrap();
    assert_eq!(first.member, 1);
    assert_eq!(
        first.failure,
        Some(FileSituationReadFailure::ReplayRejected)
    );
    assert!(matches!(first.observation, Knowledge::Unknown { .. }));
    let second = report.page(first.next.as_ref(), 64).unwrap();
    assert_eq!(second.member, 2);
    assert!(second.next.is_none());
    assert!(!report.coverage().all_members_known());
    assert_eq!(before, (bad.files(), good.files()));
}

#[test]
fn fleet_change_pages_reject_foreign_tokens_and_remain_at_the_original_image() {
    let root = Root::new();
    let (mut host, _) = create(&root);
    let anchor = host.history_anchor().unwrap();
    propose(&mut host, 2, true);
    propose(&mut host, 4, true);
    let make = || comparison(vec![(1, Some(anchored(&root, &anchor)))]);
    let pending = make();
    let other = make().complete().unwrap();
    propose(&mut host, 6, true);
    let report = pending.complete().unwrap();
    let first = report.page(None, 1).unwrap();
    let token = first.next.as_ref().unwrap();
    assert_eq!(
        other.page(Some(token), 1).err(),
        Some(Error::Binding.into())
    );
    assert_eq!(report.page(None, 0).err(), Some(Error::InvalidInput.into()));
    assert_eq!(report.page(None, 65).err(), Some(Error::Limit.into()));
    let last = report.page(Some(token), 1).unwrap();
    let again = report.page(Some(token), 1).unwrap();
    assert_eq!(observed(&last), observed(&again));
    assert!(last.next.is_none());
    let (changed, basis) = observed(&last);
    assert_eq!(changed.changed_attempts, 2);
    assert_eq!(changed.offset, 1);
    assert_eq!(changed.changes[0].after.unwrap().attempt, 4);
    assert_eq!(basis, observed(&first).1);
    assert!(basis.after.journal_revision < host.revision());
}
