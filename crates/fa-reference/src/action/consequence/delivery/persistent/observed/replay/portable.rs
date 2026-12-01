//! Bounded, exact portable evidence for a completed full-input review.
//!
//! The original policy codec retains the action, policy and accepted votes; the
//! original journal view codec retains every actual helper byte and its metadata.
//! Decoding checks consistency, never origin or trust. Verification requires an
//! independently supplied full anchor. Replacing both files remains outside this
//! reference claim, and no result is a permit or a claim of current eligibility.

use super::super::super::codec::shared::{Reader, Writer};
use super::super::views;
use crate::Error;
use crate::action::consequence::gate::containment::session::policy::controller::{
    DecisionArchive, ReplayedDecision, ReviewAnchor, replay::MAX_ARCHIVE_BYTES,
};
use crate::action::consequence::oversight::{
    CommitteeContract, CommitteeInput, HelperContract, ReviewWindow,
    replay::{OBSERVED_ARCHIVE_VERSION, ObservedDecisionArchive, ObservedReviewAnchor},
};
use crate::action::{ElapsedTick, FrozenAction};
use crate::full_input::PartKind;
use crate::reducer::MAX_VOTES;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Bounds either complete wire object before any untrusted body is decoded.
/// Per-view, committee, policy and vote limits apply independently as well.
pub const MAX_OBSERVED_REVIEW_BYTES: usize = 8 * 1024 * 1024;
pub const OBSERVED_ANCHOR_MAGIC: &[u8] = b"FA-OBSERVED-ANCHOR\0";
pub const OBSERVED_ARCHIVE_MAGIC: &[u8] = b"FA-OBSERVED-DECISION\0";
const WIRE_VERSION: u32 = 1;

/// Encode the independently retained pre-vote basis without changing its bytes,
/// profile, projection, question, input revision or deadline semantics.
pub fn encode_anchor(anchor: &ObservedReviewAnchor) -> Result<Vec<u8>, Error> {
    validate_anchor(anchor)?;
    let policy = anchor.policy.to_bytes()?;
    let mut writer = writer(OBSERVED_ANCHOR_MAGIC)?;
    writer.blob(&policy)?;
    write_basis(
        &mut writer,
        &anchor.inputs,
        anchor.input_revision,
        anchor.window,
        anchor.started_at,
    )?;
    Ok(writer.finish())
}

/// Decode exact historical data. This does not establish that the caller
/// retained the anchor independently or that its provider capture was genuine.
pub fn decode_anchor(bytes: &[u8]) -> Result<ObservedReviewAnchor, Error> {
    let mut reader = reader(bytes, OBSERVED_ANCHOR_MAGIC)?;
    let policy = ReviewAnchor::from_bytes(reader.blob(MAX_ARCHIVE_BYTES)?)?;
    let basis = read_basis(&mut reader, &policy.action)?;
    reader.end()?;
    let anchor = ObservedReviewAnchor {
        policy,
        inputs: basis.inputs,
        input_revision: basis.input_revision,
        window: basis.window,
        started_at: basis.started_at,
    };
    if encode_anchor(&anchor)?.as_slice() != bytes {
        return Err(Error::Binding);
    }
    Ok(anchor)
}

/// Encode only after the original full-input verifier accepts the complete
/// original transcript and accepted phase times against its own retained basis.
/// This consistency check does not authenticate that basis.
pub fn encode_archive(archive: &ObservedDecisionArchive) -> Result<Vec<u8>, Error> {
    let basis = archive_anchor(archive);
    validate_anchor(&basis)?;
    archive.verify(&basis)?;
    let policy = archive.policy.to_bytes()?;
    let mut writer = writer(OBSERVED_ARCHIVE_MAGIC)?;
    writer.u32(archive.version)?;
    writer.blob(&policy)?;
    write_basis(
        &mut writer,
        &archive.inputs,
        archive.input_revision,
        archive.window,
        archive.started_at,
    )?;
    write_times(&mut writer, &archive.commit_times)?;
    writer.u64(archive.reveals_opened_at.0)?;
    write_times(&mut writer, &archive.reveal_times)?;
    writer.u64(archive.completed_at.0)?;
    Ok(writer.finish())
}

/// Decode and replay consistency only. A consumer must still verify against
/// its independently supplied full anchor, not an anchor reconstructed here.
pub fn decode_archive(bytes: &[u8]) -> Result<ObservedDecisionArchive, Error> {
    let mut reader = reader(bytes, OBSERVED_ARCHIVE_MAGIC)?;
    let version = reader.u32()?;
    if version != OBSERVED_ARCHIVE_VERSION {
        return Err(Error::InvalidInput);
    }
    let policy = DecisionArchive::from_bytes(reader.blob(MAX_ARCHIVE_BYTES)?)?;
    let basis = read_basis(&mut reader, &policy.anchor.action)?;
    let archive = ObservedDecisionArchive {
        version,
        policy,
        inputs: basis.inputs,
        input_revision: basis.input_revision,
        window: basis.window,
        started_at: basis.started_at,
        commit_times: read_times(&mut reader)?,
        reveals_opened_at: ElapsedTick(reader.u64()?),
        reveal_times: read_times(&mut reader)?,
        completed_at: ElapsedTick(reader.u64()?),
    };
    reader.end()?;
    // This uses the original complete verifier and rejects any noncanonical
    // representation. No self-asserted success bit enters the decoded object.
    if encode_archive(&archive)?.as_slice() != bytes {
        return Err(Error::Binding);
    }
    Ok(archive)
}

/// Verify a portable original review against an independently selected full
/// pre-vote anchor. Neither local equality nor decoding authenticates a source.
pub fn verify_archive_bytes(
    bytes: &[u8],
    expected: &ObservedReviewAnchor,
) -> Result<ReplayedDecision, Error> {
    decode_archive(bytes)?.verify(expected)
}

fn writer(magic: &[u8]) -> Result<Writer, Error> {
    let mut writer = Writer::new(MAX_OBSERVED_REVIEW_BYTES);
    writer.raw(magic)?;
    writer.u32(WIRE_VERSION)?;
    Ok(writer)
}

fn reader<'a>(bytes: &'a [u8], magic: &[u8]) -> Result<Reader<'a>, Error> {
    if bytes.len() > MAX_OBSERVED_REVIEW_BYTES {
        return Err(Error::Limit);
    }
    let mut reader = Reader::new(bytes);
    if reader.take(magic.len())? != magic || reader.u32()? != WIRE_VERSION {
        return Err(Error::InvalidInput);
    }
    Ok(reader)
}

struct Basis {
    inputs: Rc<CommitteeInput>,
    input_revision: u64,
    window: ReviewWindow,
    started_at: ElapsedTick,
}

fn write_basis(
    writer: &mut Writer,
    inputs: &CommitteeInput,
    input_revision: u64,
    window: ReviewWindow,
    started_at: ElapsedTick,
) -> Result<(), Error> {
    views::write(writer, inputs.views())?;
    writer.u64(input_revision)?;
    writer.u64(window.commit_by.0)?;
    writer.u64(window.reveal_by.0)?;
    writer.u64(started_at.0)
}

fn read_basis(reader: &mut Reader<'_>, action: &FrozenAction) -> Result<Basis, Error> {
    let views = views::read(reader)?;
    // CommitteeInput has no public unchecked constructor. Recover only the
    // effective contract already present in each exact view, then use its
    // ORIGINAL capture validation, including action/question/epoch bindings,
    // complete omissions and windows, tenant checks and the aggregate budget.
    // An absent question or unusable projection refuses rather than inventing
    // defaults or normalizing the retained view.
    let mut contracts = BTreeMap::new();
    for (member, view) in &views {
        let input = view.actual_input();
        let question = input
            .ordered_parts()
            .iter()
            .position(|part| part.kind == PartKind::Question)
            .ok_or(Error::Incomplete)?;
        contracts.insert(
            member.clone(),
            HelperContract::new(
                input.input_profile().clone(),
                view.authorization().projection_id,
                input.part_bytes(question)?.to_vec(),
            )?,
        );
    }
    let contract = CommitteeContract::new(contracts)?;
    let inputs = Rc::new(CommitteeInput::capture(action, &contract, views)?);
    Ok(Basis {
        inputs,
        input_revision: reader.u64()?,
        window: ReviewWindow {
            commit_by: ElapsedTick(reader.u64()?),
            reveal_by: ElapsedTick(reader.u64()?),
        },
        started_at: ElapsedTick(reader.u64()?),
    })
}

fn validate_anchor(anchor: &ObservedReviewAnchor) -> Result<(), Error> {
    if anchor.input_revision == 0
        || anchor.inputs.action() != &anchor.policy.action
        || !anchor
            .inputs
            .views()
            .keys()
            .eq(anchor.policy.congress.members.keys())
    {
        return Err(Error::Binding);
    }
    if !(anchor.started_at < anchor.window.commit_by
        && anchor.window.commit_by < anchor.window.reveal_by
        && anchor.window.reveal_by <= anchor.inputs.action().spec().deadline)
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn archive_anchor(archive: &ObservedDecisionArchive) -> ObservedReviewAnchor {
    ObservedReviewAnchor {
        policy: archive.policy.anchor.clone(),
        inputs: Rc::clone(&archive.inputs),
        input_revision: archive.input_revision,
        window: archive.window,
        started_at: archive.started_at,
    }
}

fn write_times(writer: &mut Writer, times: &[ElapsedTick]) -> Result<(), Error> {
    if times.len() > MAX_VOTES {
        return Err(Error::Limit);
    }
    writer.count(times.len())?;
    for time in times {
        writer.u64(time.0)?;
    }
    Ok(())
}

fn read_times(reader: &mut Reader<'_>) -> Result<Vec<ElapsedTick>, Error> {
    let count = reader.count(MAX_VOTES)?;
    (0..count).map(|_| reader.u64().map(ElapsedTick)).collect()
}
