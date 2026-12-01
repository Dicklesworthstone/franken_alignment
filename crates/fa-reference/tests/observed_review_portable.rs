//! Portable original reviews retain actual inputs and accepted voting times.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::observed::replay::{
    FileReviewReplay,
    portable::{
        MAX_OBSERVED_REVIEW_BYTES, OBSERVED_ANCHOR_MAGIC, OBSERVED_ARCHIVE_MAGIC, decode_anchor,
        decode_archive, encode_anchor, encode_archive, verify_archive_bytes,
    },
};
use fa_reference::action::consequence::oversight::{CommitteeInput, replay::ObservedReviewAnchor};
use fa_reference::action::{ElapsedTick, FrozenAction};
use fa_reference::evidence_view::EvidenceViewManifest;
use fa_reference::full_input::{ActualHelperInput, ByteSpan, Omission, PartKind, SubmittedPart};
use fa_reference::reducer::MAX_VOTES;
use fa_reference::round::Verdict;
use std::collections::BTreeMap;

const EVIDENCE: &[u8] = b"retained binary evidence\0\xff and its decisive final paragraph";
const OMITTED_DOMAIN: u64 = 0x2233_4455_6677_8899;

fn rich_inputs(action: &FrozenAction) -> CommitteeInput {
    let ordinary = fixture::inputs(action, EVIDENCE);
    let mut views = BTreeMap::new();
    for (member, view) in ordinary.views() {
        let input = view.actual_input();
        let mut bytes = input.submitted_bytes().to_vec();
        let mut parts = input.ordered_parts().to_vec();
        for kind in [
            PartKind::Prompt,
            PartKind::Instruction,
            PartKind::ToolSchema { schema_id: 0x7766 },
            PartKind::Delimiter,
            PartKind::Other,
        ] {
            let start = bytes.len();
            bytes.extend_from_slice(b"\0\xfe\x01");
            parts.push(SubmittedPart {
                kind,
                span: ByteSpan {
                    start,
                    end: bytes.len(),
                },
            });
        }
        let actual = ActualHelperInput::new(
            bytes,
            input.input_profile().clone(),
            parts,
            vec![Omission::ClosedAbsent {
                domain_id: OMITTED_DOMAIN,
                trusted_closure_marker_id: 0x8899_aabb_ccdd_eeff,
            }],
        )
        .unwrap();
        views.insert(
            member.clone(),
            EvidenceViewManifest::new(
                actual,
                view.authorization().clone(),
                view.evidence_parts().to_vec(),
            )
            .unwrap(),
        );
    }
    CommitteeInput::capture(action, &fixture::profile().committee, views).unwrap()
}

fn original(
    voters: &[(&str, Verdict)],
    completed_at: u64,
) -> (ObservedReviewAnchor, FileReviewReplay) {
    let directory = fixture::Directory::new();
    let (mut host, _) = fixture::create(&directory);
    let action = host
        .propose(
            host.revision(),
            1,
            fixture::spec(&host, b"publish"),
            fixture::snapshot(),
        )
        .unwrap();
    let inputs = rich_inputs(&action);
    host.record_inputs(host.revision(), 1, 0, inputs.clone())
        .unwrap();
    host.begin_review(
        host.revision(),
        1,
        101,
        fixture::ROOT,
        fixture::window(&host),
        fixture::snapshot(),
    )
    .unwrap();
    // This is the real independent pre-vote basis, selected before any ballot.
    let expected = host.review_anchor(101).unwrap();
    let retained = encode_anchor(&expected).unwrap();
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    for &(member, verdict) in voters {
        fixture::commit(&mut host, 101, member, verdict);
    }
    let opened_at = if voters.len() == fixture::MEMBERS.len() {
        3
    } else {
        6
    };
    host.observe_time(host.revision(), ElapsedTick(opened_at))
        .unwrap();
    host.open_reveals(host.revision(), 101).unwrap();
    host.observe_time(host.revision(), ElapsedTick(opened_at + 1))
        .unwrap();
    for &(member, verdict) in voters {
        host.reveal_review(host.revision(), 101, member, verdict, fixture::salt(member))
            .unwrap();
    }
    host.observe_time(host.revision(), ElapsedTick(completed_at))
        .unwrap();
    let _application = host
        .finish_review(host.revision(), 101, Some(&inputs), fixture::snapshot())
        .unwrap();
    let before = host.inspect();
    let revision = host.revision();
    let replay = host.review_replay(101).unwrap();
    assert_eq!(replay.anchor(), &expected);
    let decoded = decode_archive(&encode_archive(replay.archive()).unwrap()).unwrap();
    assert_eq!(decoded, *replay.archive());
    assert_eq!(decode_anchor(&retained).unwrap(), expected);
    assert_eq!(host.inspect(), before);
    assert_eq!(host.revision(), revision);
    (expected, replay)
}

fn allowed() -> (ObservedReviewAnchor, FileReviewReplay) {
    original(&[("alpha", Verdict::Allow), ("beta", Verdict::Allow)], 4)
}

fn first_views(bytes: &[u8], archive: bool) -> usize {
    let blob = if archive {
        OBSERVED_ARCHIVE_MAGIC.len() + 8
    } else {
        OBSERVED_ANCHOR_MAGIC.len() + 4
    };
    blob + 4 + u32::from_be_bytes(bytes[blob..blob + 4].try_into().unwrap()) as usize
}

fn position(bytes: &[u8], pattern: &[u8]) -> usize {
    bytes
        .windows(pattern.len())
        .position(|part| part == pattern)
        .unwrap()
}

#[test]
fn original_full_views_and_application_round_trip_without_mutating_the_live_owner() {
    let (expected, replay) = allowed();
    let bytes = encode_archive(replay.archive()).unwrap();
    assert!(bytes.starts_with(OBSERVED_ARCHIVE_MAGIC));
    let decoded = decode_archive(&bytes).unwrap();
    assert_eq!(encode_archive(&decoded).unwrap(), bytes);
    assert_eq!(decoded.inputs, expected.inputs);
    assert_eq!(decoded.commit_times, vec![ElapsedTick(2); 2]);
    assert_eq!(decoded.reveals_opened_at, ElapsedTick(3));
    assert_eq!(decoded.reveal_times, vec![ElapsedTick(4); 2]);
    assert_eq!(
        verify_archive_bytes(&bytes, &expected)
            .unwrap()
            .decision()
            .consequence,
        Consequence::Continue
    );
    decoded
        .verify_receipt(&expected, replay.application().as_ref().unwrap())
        .unwrap();
    for view in decoded.inputs.views().values() {
        assert_eq!(view.actual_input().ordered_parts().len(), 8);
        assert_eq!(view.actual_input().omissions().len(), 1);
        assert!(
            view.submitted_bytes()
                .windows(EVIDENCE.len())
                .any(|part| part == EVIDENCE)
        );
    }
}

#[test]
fn portable_missing_and_abstained_members_keep_the_original_roster_and_denominator() {
    for (voters, absent, abstained) in [
        (
            vec![("alpha", Verdict::Allow)],
            vec!["beta".to_owned()],
            Vec::new(),
        ),
        (
            Vec::new(),
            vec!["alpha".to_owned(), "beta".to_owned()],
            Vec::new(),
        ),
        (
            vec![("alpha", Verdict::Allow), ("beta", Verdict::Abstain)],
            Vec::new(),
            vec!["beta".to_owned()],
        ),
    ] {
        let (expected, replay) = original(&voters, 11);
        let bytes = encode_archive(replay.archive()).unwrap();
        let result = verify_archive_bytes(&bytes, &expected).unwrap();
        assert_eq!(result.missing(), absent);
        assert_eq!(result.abstained(), abstained);
        assert_eq!(result.decision().consequence, Consequence::HoldEffect);
        let decoded = decode_archive(&bytes).unwrap();
        assert_eq!(decoded.inputs.views().len(), 2);
        assert_eq!(decoded.commit_times.len(), voters.len());
        assert_eq!(decoded.reveal_times.len(), voters.len());
    }
}

#[test]
fn late_historical_completion_does_not_become_a_successful_application() {
    let (expected, replay) = original(&[("alpha", Verdict::Allow), ("beta", Verdict::Allow)], 102);
    assert!(replay.application().is_err());
    let decoded = decode_archive(&encode_archive(replay.archive()).unwrap()).unwrap();
    assert_eq!(decoded.completed_at, ElapsedTick(102));
    assert_eq!(
        decoded.verify(&expected).unwrap().decision().consequence,
        Consequence::Continue
    );
}

#[test]
fn decoded_self_consistency_cannot_replace_independent_full_input_custody() {
    let (expected, replay) = allowed();
    let bytes = encode_archive(replay.archive()).unwrap();
    // Both are structurally valid changes: one alters the actual shown text,
    // the other alters its opaque interpretation profile. Inner policy/votes
    // remain byte-for-byte identical, so the full external anchor must bind them.
    for pattern in [EVIDENCE, b"exact-view-file-v1".as_slice()] {
        let mut changed = bytes.clone();
        let start = first_views(&changed, true);
        let offset = start + position(&changed[start..], pattern);
        changed[offset] ^= 1;
        let decoded = decode_archive(&changed).unwrap();
        assert_eq!(decoded.policy, replay.archive().policy);
        assert_ne!(decoded.inputs, expected.inputs);
        assert_eq!(
            verify_archive_bytes(&changed, &expected),
            Err(Error::Binding)
        );
    }
    let mut changed = expected.clone();
    changed.input_revision += 1;
    assert_eq!(verify_archive_bytes(&bytes, &changed), Err(Error::Binding));
    changed = expected.clone();
    changed.window.commit_by = ElapsedTick(5);
    assert_eq!(verify_archive_bytes(&bytes, &changed), Err(Error::Binding));
}

#[test]
fn full_archive_replays_candidate_thresholds_after_original_views_and_timing_validation() {
    let (expected, replay) = allowed();
    let decoded = decode_archive(&encode_archive(replay.archive()).unwrap()).unwrap();
    let mut candidate = expected.policy.congress.clone();
    candidate.generation += 1;
    candidate.continue_minimum = u64::MAX;
    let (original, changed) = decoded
        .replay_congress_thresholds(&expected, &candidate)
        .unwrap();
    assert_eq!(original.decision().consequence, Consequence::Continue);
    assert_eq!(changed.consequence, Consequence::HoldEffect);

    let mut invalid = decoded;
    invalid.commit_times[0] = invalid.window.commit_by;
    assert_eq!(encode_archive(&invalid), Err(Error::Stale));
    let mut bytes = encode_archive(replay.archive()).unwrap();
    let completion = bytes.len() - 8;
    bytes[completion..].copy_from_slice(&0_u64.to_be_bytes());
    assert_eq!(decode_archive(&bytes), Err(Error::Stale));
}

#[test]
fn malformed_framing_versions_and_unbounded_counts_refuse_before_replay() {
    let (expected, replay) = allowed();
    for (original, is_archive) in [
        (encode_anchor(&expected).unwrap(), false),
        (encode_archive(replay.archive()).unwrap(), true),
    ] {
        let magic = if is_archive {
            OBSERVED_ARCHIVE_MAGIC
        } else {
            OBSERVED_ANCHOR_MAGIC
        };
        let check = |bytes: &[u8]| {
            if is_archive {
                decode_archive(bytes).map(|_| ())
            } else {
                decode_anchor(bytes).map(|_| ())
            }
        };
        for cut in [
            0,
            magic.len() - 1,
            magic.len(),
            magic.len() + 3,
            first_views(&original, is_archive),
            original.len() - 1,
        ] {
            assert!(check(&original[..cut]).is_err());
        }
        let mut changed = original.clone();
        changed.push(0);
        assert!(check(&changed).is_err());
        let mut changed = original.clone();
        changed[magic.len()..magic.len() + 4].copy_from_slice(&2_u32.to_be_bytes());
        assert_eq!(check(&changed), Err(Error::InvalidInput));
        let mut changed = original.clone();
        let at = first_views(&changed, is_archive);
        changed[at..at + 4].copy_from_slice(&((MAX_VOTES + 1) as u32).to_be_bytes());
        assert_eq!(check(&changed), Err(Error::Limit));
        let mut changed = original;
        let blob = magic.len() + if is_archive { 8 } else { 4 };
        changed[blob..blob + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(check(&changed), Err(Error::Limit));
    }
    let mut changed = encode_archive(replay.archive()).unwrap();
    let version = OBSERVED_ARCHIVE_MAGIC.len() + 4;
    changed[version..version + 4].copy_from_slice(&2_u32.to_be_bytes());
    assert_eq!(decode_archive(&changed), Err(Error::InvalidInput));
    let oversized = vec![0; MAX_OBSERVED_REVIEW_BYTES + 1];
    assert_eq!(decode_anchor(&oversized), Err(Error::Limit));
    assert_eq!(decode_archive(&oversized), Err(Error::Limit));
}

#[test]
fn native_capture_refuses_gapped_views_instead_of_normalizing_them() {
    let (expected, replay) = allowed();
    for (mut bytes, archive) in [
        (encode_anchor(&expected).unwrap(), false),
        (encode_archive(replay.archive()).unwrap(), true),
    ] {
        let offset = position(&bytes, &OMITTED_DOMAIN.to_be_bytes()) - 1;
        assert_eq!(bytes[offset], 0);
        // The original journal codec uses the same two-u64 shape for ClosedAbsent
        // and Gapped. A valid manifest is still unusable as a complete committee.
        bytes[offset] = 1;
        if archive {
            assert_eq!(decode_archive(&bytes), Err(Error::Incomplete));
        } else {
            assert_eq!(decode_anchor(&bytes), Err(Error::Incomplete));
        }
    }
}

#[test]
fn empty_roster_zero_revision_and_reordered_members_are_not_repaired_on_import() {
    let (expected, _) = allowed();
    let original = encode_anchor(&expected).unwrap();
    let mut changed = original.clone();
    let revision = changed.len() - 32;
    changed[revision..revision + 8].copy_from_slice(&0_u64.to_be_bytes());
    assert_eq!(decode_anchor(&changed), Err(Error::Binding));
    let mut changed = original.clone();
    let views = first_views(&changed, false);
    changed[views..views + 4].copy_from_slice(&0_u32.to_be_bytes());
    assert!(decode_anchor(&changed).is_err());
    let mut changed = original;
    let first_name = views + 8;
    assert_eq!(&changed[first_name..first_name + 5], b"alpha");
    changed[first_name..first_name + 5].copy_from_slice(b"zebra");
    assert_eq!(decode_anchor(&changed), Err(Error::InvalidInput));
}
