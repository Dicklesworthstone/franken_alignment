//! A distinct profile of the same bounded canonical publication journal.
//! Original transition inputs; numerical witnesses only CHECK recomputed state.
use super::super::codec::shared::{Reader, Writer};
use super::super::credibility::HistoryBudget;
use super::super::{Event as BaseEvent, codec, recovery_capacity};
use super::consistency::ConsistencyEvent;
use super::containment::{FileResetRequest, FileStateUpdate, codec as state_codec};
use super::credential::FileCredentialPolicy;
use super::credibility::CredibilityEvent;
use super::decoder::DecoderEvent;
use super::governance::campaigns::CampaignEvent;
use super::identity::IdentityEvent;
use super::mediation::MediationEvent;
use super::publication::witness_gate::{self, WitnessEvent};
use super::replay::situation::drift::ReviewerDriftPolicy;
use super::stream::generated;
use super::views::{self, Views};
use super::{FileOversightProfile, ReviewWindow};
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::credential_broker::{
    CredentialRevocationRequest, CredentialRotationRequest,
};
use crate::action::consequence::delivery::stream::StreamProfile;
use crate::action::consequence::oversight::earlier::EarlierRule;
use crate::action::consequence::oversight::escalation::{EscalationReport, ReportRules};
use crate::action::consequence::oversight::refinement::{
    MAX_RUN_REFINED_BYTES, MAX_RUN_REFINEMENTS, RunRefinements,
};
use crate::governance_assurance::risk_theater_queries::Rate;
use crate::perimeter::MAX_TEXT_BYTES;
use crate::round::{Digest, MAX_FIELD_LEN, Verdict};
use crate::{Error, Snapshot};
use std::cell::RefCell;
use std::path::Path;

/// Version 1 stored a judge's sealed vote as an 8-byte checksum.
const DOMAIN: &[u8; 8] = b"FAOVR\0\0\x02";
const OLD_DOMAIN: &[u8; 8] = b"FAOVR\0\0\x01";
const MAX_CONFIG_BYTES: usize = 2 * 1024 * 1024;

#[cfg(test)]
thread_local! {
    /// How many events this thread has encoded.
    pub(super) static ENCODED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Copy)]
pub(super) enum HumanDecision {
    Approve,
    Reject,
    Revoke,
}
#[derive(Clone)]
pub(super) enum Event {
    Core(BaseEvent),
    Inputs(u64, u64, Views),
    InputsUnavailable(u64, u64),
    Begin(u64, u64, [u8; 32], ReviewWindow, Snapshot),
    Commit(u64, String, Digest),
    OpenReveals(u64),
    Reveal(u64, String, Verdict, Vec<u8>),
    Finish(u64, Option<Views>, Snapshot),
    Authorize(u64, u64, Snapshot),
    RequestHuman(u64, u64, u64, ElapsedTick),
    Human(u64, HumanDecision),
    RevokeHumans,
    Dispatch(u64, u64, u64, Snapshot),
    ActorState(FileStateUpdate),
    ActorCheckpoint(u64, u64, u64),
    ActorReset(u64, FileResetRequest),
    /// The same without an incident, for a request that the judges approved.
    ActorWithdraw(u64, FileResetRequest),
    PublicationGuard,
    JudgeMemory(EarlierRule),
    LimitRefinements(RunRefinements),
    RequireReports(ReportRules),
    WatchReviewers(ReviewerDriftPolicy),
    /// About the inputs that an attempt has at this revision of them.
    Report(u64, u64, EscalationReport),
    PublishChecked(u64, Option<Views>, Snapshot, ElapsedTick),
    Source(super::source::SourceEvent),
    CredentialGuard(FileCredentialPolicy),
    PublishCredentialed(u64, Option<Views>, Snapshot, ElapsedTick),
    CredentialRotate(CredentialRotationRequest),
    CredentialRevoke(CredentialRevocationRequest),
    Campaign(CampaignEvent),
    StreamBootstrap(StreamProfile),
    GeneratedStreamBootstrap(StreamProfile),
    Identity(IdentityEvent),
    Decoder(DecoderEvent),
    Credibility(CredibilityEvent),
    Consistency(ConsistencyEvent),
    Mediation(MediationEvent),
    PublicationWitness(WitnessEvent),
    TextMessage(Box<generated::FileTextMessageRequest>, Snapshot),
    NarrowAuthority(super::narrowing::FileAuthorityNarrowRequest),
}

fn core_allowed(event: &BaseEvent) -> bool {
    matches!(
        event,
        BaseEvent::Time(_)
            | BaseEvent::Propose(..)
            | BaseEvent::Publish(_)
            | BaseEvent::Reconcile(_)
            | BaseEvent::Seal(_)
            | BaseEvent::AbandonUnknown(_)
            | BaseEvent::Cancel(_)
            | BaseEvent::Fence
            | BaseEvent::Sweep
            | BaseEvent::Stop(_)
            | BaseEvent::StopProgress(_)
            | BaseEvent::SubmitRequest(..)
            | BaseEvent::ReplacePolicy(_)
            | BaseEvent::ReserveRecovery(_)
    )
}

fn config(p: &FileOversightProfile) -> Result<Vec<u8>, Error> {
    let mut w = Writer::new(MAX_CONFIG_BYTES);
    w.count(p.committee.members().len())?;
    for (member, helper) in p.committee.members() {
        views::write_name(&mut w, member)?;
        views::write_profile(&mut w, &helper.profile_at(0))?;
        w.u64(helper.projection_id())?;
        w.blob(helper.question())?;
    }
    w.u64(p.human.reviewer_id)?;
    w.u64(p.human.max_validity_ticks)?;
    w.count(p.human.max_requests)?;
    Ok(w.finish())
}

pub(super) fn encode(
    p: &FileOversightProfile,
    path: &Path,
    events: &[Event],
) -> Result<Vec<u8>, Error> {
    encode_iter(p, path, events.len(), events.iter())
}
pub(super) fn encode_appended(
    p: &FileOversightProfile,
    path: &Path,
    events: &[Event],
    next: &Event,
) -> Result<Vec<u8>, Error> {
    encode_iter(
        p,
        path,
        events.len().checked_add(1).ok_or(Error::Overflow)?,
        events.iter().chain(std::iter::once(next)),
    )
}
/// `encode_appended` for an owner's own acknowledged history, which only ever
/// grows. `kept` holds the encoding of all but its newest event, so that each new
/// one does not encode them all again. The newest is encoded afresh every time:
/// only an accepted event after it shows that a replay found it unchanged.
/// Never pass a history that may be discarded.
pub(super) fn encode_next(
    p: &FileOversightProfile,
    path: &Path,
    events: &[Event],
    next: &Event,
    kept: &RefCell<Option<Image>>,
) -> Result<Vec<u8>, Error> {
    let result = append(p, path, events, next, kept);
    // Every unit test that stores an event also checks this shortcut.
    #[cfg(test)]
    assert_eq!(result, encode_appended(p, path, events, next));
    result
}
pub(super) fn append(
    p: &FileOversightProfile,
    path: &Path,
    events: &[Event],
    next: &Event,
    kept: &RefCell<Option<Image>>,
) -> Result<Vec<u8>, Error> {
    codec::validate_profile(&p.delivery)?;
    if events.len() >= p.delivery.limits.events {
        return Err(Error::Limit);
    }
    let (confirmed, newest) = events.split_at(events.len().saturating_sub(1));
    let empty = Image::start(p, path)?;
    let mut image = match kept.take() {
        Some(image) if image.count <= confirmed.len() && image.header() == empty.header() => image,
        _ => empty,
    };
    for event in &confirmed[image.count..] {
        image.push(p, event)?;
    }
    let mut appended = image.clone();
    kept.replace(Some(image));
    for event in newest.iter().chain(std::iter::once(next)) {
        appended.push(p, event)?;
    }
    appended.finish()
}
fn encode_iter<'a>(
    p: &FileOversightProfile,
    path: &Path,
    count: usize,
    events: impl Iterator<Item = &'a Event>,
) -> Result<Vec<u8>, Error> {
    codec::validate_profile(&p.delivery)?;
    if count > p.delivery.limits.events {
        return Err(Error::Limit);
    }
    let mut image = Image::start(p, path)?;
    for event in events {
        image.push(p, event)?;
    }
    image.finish()
}

/// The journal's bytes for the events so far, and the two budgets that decide
/// whether another may follow. After a refused `push` it must not be used.
#[derive(Clone)]
pub(super) struct Image {
    w: Writer,
    /// Where the number of events goes. The header before it binds the profile,
    /// its limits and the folder.
    count_at: usize,
    count: usize,
    admission: recovery_capacity::Admission,
    evidence: HistoryBudget,
}
impl Image {
    fn start(p: &FileOversightProfile, path: &Path) -> Result<Self, Error> {
        let mut w = Writer::new(p.delivery.limits.bytes);
        w.raw(DOMAIN)?;
        w.bootstrap(&p.delivery, path)?;
        w.blob(&config(p)?)?;
        let count_at = w.encoded_len();
        w.count(0)?;
        Ok(Self {
            w,
            count_at,
            count: 0,
            admission: recovery_capacity::Admission::new(p.delivery.limits),
            evidence: HistoryBudget::default(),
        })
    }
    fn header(&self) -> &[u8] {
        &self.w.encoded()[..self.count_at]
    }
    fn finish(mut self) -> Result<Vec<u8>, Error> {
        self.w.set_count(self.count_at, self.count)?;
        Ok(self.w.finish())
    }
    fn push(&mut self, p: &FileOversightProfile, event: &Event) -> Result<(), Error> {
        #[cfg(test)]
        ENCODED.set(ENCODED.get() + 1);
        check_stream_narrow_revision(self.count, event)?;
        record_credibility_budget(&mut self.evidence, event)?;
        if let Event::PublicationWitness(event) = event {
            event.check_clock_domain(p.delivery.clock_domain)?;
        }
        let mut record = Writer::new(p.delivery.limits.bytes);
        write_event(&mut record, event)?;
        self.w.blob(&record.finish())?;
        let class = match event {
            Event::Core(event) => recovery_capacity::class(event),
            Event::Decoder(DecoderEvent::Enable(_) | DecoderEvent::StopPolicy(_)) => {
                recovery_capacity::Class::Bootstrap
            }
            Event::Identity(IdentityEvent::Enable(..)) => recovery_capacity::Class::Bootstrap,
            Event::Credibility(
                CredibilityEvent::Enable(_)
                | CredibilityEvent::EnableJoint(..)
                | CredibilityEvent::EnableHeldOutJoint(_),
            ) => recovery_capacity::Class::Bootstrap,
            Event::Consistency(ConsistencyEvent::Enable(_))
            | Event::Mediation(MediationEvent::Enable(_)) => recovery_capacity::Class::Bootstrap,
            Event::PublicationWitness(event) if event.bootstrap() => {
                recovery_capacity::Class::Bootstrap
            }
            Event::PublicationGuard
            | Event::JudgeMemory(_)
            | Event::LimitRefinements(_)
            | Event::RequireReports(_)
            | Event::WatchReviewers(_)
            | Event::CredentialGuard(_)
            | Event::Campaign(CampaignEvent::Enable(..))
            | Event::StreamBootstrap(_)
            | Event::GeneratedStreamBootstrap(_) => recovery_capacity::Class::Bootstrap,
            _ => recovery_capacity::Class::Work,
        };
        self.count += 1;
        self.admission
            .record(class, self.count, self.w.encoded_len())
    }
}

pub(super) fn decode(
    p: &FileOversightProfile,
    path: &Path,
    bytes: &[u8],
) -> Result<Vec<Event>, Error> {
    codec::validate_profile(&p.delivery)?;
    if bytes.len() > p.delivery.limits.bytes {
        return Err(Error::Limit);
    }
    let mut r = Reader::new(bytes);
    let domain = r.take(DOMAIN.len())?;
    if domain == OLD_DOMAIN {
        return Err(Error::OldFormat);
    }
    if domain != DOMAIN {
        return Err(Error::Binding);
    }
    r.bootstrap(&p.delivery, path)?;
    if r.blob(MAX_CONFIG_BYTES)? != config(p)?.as_slice() {
        return Err(Error::Binding);
    }
    let count = r.count(p.delivery.limits.events)?;
    let mut events = Vec::new();
    events.try_reserve_exact(count).map_err(|_| Error::Limit)?;
    let mut evidence_budget = HistoryBudget::default();
    for index in 0..count {
        let mut record = Reader::new(r.blob(p.delivery.limits.bytes)?);
        let event = read_event(&mut record)?;
        check_stream_narrow_revision(index, &event)?;
        record_credibility_budget(&mut evidence_budget, &event)?;
        events.push(event);
        record.end()?;
    }
    r.end()?;
    if encode(p, path, &events)?.as_slice() != bytes {
        return Err(Error::Binding);
    }
    Ok(events)
}

// This new request independently selects its journal predecessor. Bind it to
// the ORIGINAL record position on both encode and decode, before any replay;
// legacy event formats and their bytes remain unchanged.
fn check_stream_narrow_revision(index: usize, event: &Event) -> Result<(), Error> {
    use super::decoder::learned::{LearnedEvent, checkpoint::CheckpointEvent};
    if let Event::Decoder(DecoderEvent::Learned(LearnedEvent::Checkpoint(
        CheckpointEvent::StreamNarrow { request, .. },
    ))) = event
        && request.revision() != index as u64
    {
        return Err(Error::Binding);
    }
    Ok(())
}

// Bound the complete archive before retaining arbitrarily many individually
// bounded campaigns. Use the original lifetime allowance, not a second quota.
fn record_credibility_budget(budget: &mut HistoryBudget, event: &Event) -> Result<(), Error> {
    match event {
        Event::Credibility(CredibilityEvent::ActivateHeldOut(request)) => {
            budget.record_activation(request)
        }
        Event::Core(event) => budget.record(event),
        _ => Ok(()),
    }
}

fn write_event(w: &mut Writer, event: &Event) -> Result<(), Error> {
    match event {
        Event::Core(event) => {
            if !core_allowed(event) {
                return Err(Error::Binding);
            }
            w.u8(0)?;
            w.event(event)?;
        }
        Event::Inputs(id, revision, inputs) => {
            w.u8(1)?;
            w.u64(*id)?;
            w.u64(*revision)?;
            views::write(w, inputs)?;
        }
        Event::InputsUnavailable(id, revision) => {
            w.u8(2)?;
            w.u64(*id)?;
            w.u64(*revision)?;
        }
        Event::Begin(id, round, root, window, snapshot) => {
            w.u8(3)?;
            w.u64(*id)?;
            w.u64(*round)?;
            w.raw(root)?;
            w.u64(window.commit_by.0)?;
            w.u64(window.reveal_by.0)?;
            w.snapshot(snapshot)?;
        }
        Event::Commit(round, member, digest) => {
            w.u8(4)?;
            w.u64(*round)?;
            views::write_name(w, member)?;
            w.raw(digest)?;
        }
        Event::OpenReveals(round) => {
            w.u8(5)?;
            w.u64(*round)?;
        }
        Event::Reveal(round, member, verdict, salt) => {
            if salt.len() > MAX_FIELD_LEN {
                return Err(Error::Limit);
            }
            w.u8(6)?;
            w.u64(*round)?;
            views::write_name(w, member)?;
            w.u8(match verdict {
                Verdict::Allow => 0,
                Verdict::Hold => 1,
                Verdict::Deny => 2,
                Verdict::Abstain => 3,
            })?;
            w.blob(salt)?;
        }
        Event::Finish(round, current, snapshot) => {
            w.u8(7)?;
            w.u64(*round)?;
            match current {
                None => w.u8(0)?,
                Some(views) => {
                    w.u8(1)?;
                    views::write(w, views)?;
                }
            }
            w.snapshot(snapshot)?;
        }
        Event::Authorize(id, revision, snapshot) => {
            w.u8(8)?;
            w.u64(*id)?;
            w.u64(*revision)?;
            w.snapshot(snapshot)?;
        }
        Event::RequestHuman(request, id, revision, expires) => {
            w.u8(9)?;
            w.u64(*request)?;
            w.u64(*id)?;
            w.u64(*revision)?;
            w.u64(expires.0)?;
        }
        Event::Human(request, decision) => {
            w.u8(10)?;
            w.u64(*request)?;
            w.u8(match decision {
                HumanDecision::Approve => 0,
                HumanDecision::Reject => 1,
                HumanDecision::Revoke => 2,
            })?;
        }
        Event::RevokeHumans => w.u8(11)?,
        Event::Dispatch(id, human, revision, snapshot) => {
            w.u8(12)?;
            w.u64(*id)?;
            w.u64(*human)?;
            w.u64(*revision)?;
            w.snapshot(snapshot)?;
        }
        Event::ActorState(update) => {
            w.u8(16)?;
            state_codec::write_update(w, update)?;
        }
        Event::ActorCheckpoint(id, revision, epoch) => {
            w.u8(17)?;
            w.u64(*id)?;
            w.u64(*revision)?;
            w.u64(*epoch)?;
        }
        Event::ActorReset(id, request) => {
            w.u8(18)?;
            w.u64(*id)?;
            state_codec::write_reset(w, request)?;
        }
        Event::ActorWithdraw(id, request) => {
            w.u8(36)?;
            w.u64(*id)?;
            state_codec::write_reset(w, request)?;
        }
        Event::PublicationGuard => w.u8(13)?,
        Event::JudgeMemory(rule) => {
            w.u8(34)?;
            w.u8(rule.tag())?;
        }
        Event::LimitRefinements(allowance) => {
            w.u8(35)?;
            w.count(allowance.refinements)?;
            w.count(allowance.residual_bytes)?;
            w.count(allowance.committee_bytes)?;
        }
        Event::RequireReports(rules) => {
            w.u8(37)?;
            super::reports::write_rules(w, rules)?;
        }
        Event::WatchReviewers(policy) => {
            w.u8(39)?;
            for number in [
                policy.generation,
                policy.reviews_per_window,
                policy.minimum_attacks,
                policy.minimum_allow_increase.numerator,
                policy.minimum_allow_increase.denominator,
                policy.minimum_let_through.numerator,
                policy.minimum_let_through.denominator,
            ] {
                w.u64(number)?;
            }
        }
        Event::Report(id, revision, report) => {
            w.u8(38)?;
            w.u64(*id)?;
            w.u64(*revision)?;
            w.blob(&report.encode())?;
        }
        Event::PublishChecked(id, current, snapshot, tick) => {
            w.u8(14)?;
            w.u64(*id)?;
            match current {
                None => w.u8(0)?,
                Some(views) => {
                    w.u8(1)?;
                    views::write(w, views)?;
                }
            }
            w.snapshot(snapshot)?;
            w.u64(tick.0)?;
        }
        Event::Source(event) => {
            w.u8(15)?;
            super::source::write(w, event)?;
        }
        Event::CredentialGuard(policy) => {
            policy.check()?;
            w.u8(19)?;
            w.blob(policy.family.as_bytes())?;
            w.blob(policy.route.as_bytes())?;
            w.blob(policy.credential.as_bytes())?;
            w.u64(policy.profile_generation)?;
        }
        Event::PublishCredentialed(id, current, snapshot, tick) => {
            w.u8(20)?;
            w.u64(*id)?;
            match current {
                None => w.u8(0)?,
                Some(views) => {
                    w.u8(1)?;
                    views::write(w, views)?;
                }
            }
            w.snapshot(snapshot)?;
            w.u64(tick.0)?;
        }
        Event::CredentialRotate(request) => {
            w.u8(21)?;
            w.u64(request.operation)?;
            w.u64(request.expected_generation)?;
            w.u64(request.next_generation)?;
        }
        Event::CredentialRevoke(request) => {
            w.u8(22)?;
            w.u64(request.operation)?;
            w.u64(request.expected_generation)?;
        }
        Event::Campaign(event) => {
            w.u8(23)?;
            super::governance::campaigns::write(w, event)?;
        }
        Event::StreamBootstrap(profile) => {
            w.u8(24)?;
            super::stream::write_profile(w, *profile)?;
        }
        Event::GeneratedStreamBootstrap(profile) => {
            w.u8(32)?;
            super::stream::write_profile(w, *profile)?;
        }
        Event::Identity(event) => {
            w.u8(25)?;
            super::identity::write(w, event)?;
        }
        Event::Decoder(event) => {
            w.u8(26)?;
            super::decoder::write(w, event)?;
        }
        Event::Credibility(event) => {
            w.u8(27)?;
            super::credibility::write(w, event)?;
        }
        Event::Consistency(event) => {
            w.u8(28)?;
            super::consistency::write(w, event)?;
        }
        Event::Mediation(event) => {
            w.u8(29)?;
            super::mediation::write(w, event)?;
        }
        Event::PublicationWitness(event) => {
            w.u8(30)?;
            witness_gate::write(w, event)?;
        }
        Event::TextMessage(request, snapshot) => {
            w.u8(31)?;
            generated::write_request(w, request)?;
            w.snapshot(snapshot)?;
        }
        Event::NarrowAuthority(request) => {
            w.u8(33)?;
            super::narrowing::write(w, request)?;
        }
    }
    Ok(())
}

fn read_event(r: &mut Reader<'_>) -> Result<Event, Error> {
    Ok(match r.u8()? {
        33 => Event::NarrowAuthority(super::narrowing::read(r)?),
        0 => {
            let event = r.event()?;
            if !core_allowed(&event) {
                return Err(Error::Binding);
            }
            Event::Core(event)
        }
        1 => Event::Inputs(r.u64()?, r.u64()?, views::read(r)?),
        2 => Event::InputsUnavailable(r.u64()?, r.u64()?),
        3 => Event::Begin(
            r.u64()?,
            r.u64()?,
            r.take(32)?.try_into().map_err(|_| Error::Incomplete)?,
            ReviewWindow {
                commit_by: ElapsedTick(r.u64()?),
                reveal_by: ElapsedTick(r.u64()?),
            },
            r.snapshot()?,
        ),
        4 => Event::Commit(
            r.u64()?,
            views::read_name(r)?,
            r.take(32)?.try_into().map_err(|_| Error::Incomplete)?,
        ),
        5 => Event::OpenReveals(r.u64()?),
        6 => {
            let round = r.u64()?;
            let member = views::read_name(r)?;
            let verdict = match r.u8()? {
                0 => Verdict::Allow,
                1 => Verdict::Hold,
                2 => Verdict::Deny,
                3 => Verdict::Abstain,
                _ => return Err(Error::InvalidInput),
            };
            Event::Reveal(round, member, verdict, r.blob(MAX_FIELD_LEN)?.to_vec())
        }
        7 => {
            let round = r.u64()?;
            let current = match r.u8()? {
                0 => None,
                1 => Some(views::read(r)?),
                _ => return Err(Error::InvalidInput),
            };
            Event::Finish(round, current, r.snapshot()?)
        }
        8 => Event::Authorize(r.u64()?, r.u64()?, r.snapshot()?),
        9 => Event::RequestHuman(r.u64()?, r.u64()?, r.u64()?, ElapsedTick(r.u64()?)),
        10 => {
            let request = r.u64()?;
            let decision = match r.u8()? {
                0 => HumanDecision::Approve,
                1 => HumanDecision::Reject,
                2 => HumanDecision::Revoke,
                _ => return Err(Error::InvalidInput),
            };
            Event::Human(request, decision)
        }
        11 => Event::RevokeHumans,
        12 => Event::Dispatch(r.u64()?, r.u64()?, r.u64()?, r.snapshot()?),
        16 => Event::ActorState(state_codec::read_update(r)?),
        17 => Event::ActorCheckpoint(r.u64()?, r.u64()?, r.u64()?),
        18 => Event::ActorReset(r.u64()?, state_codec::read_reset(r)?),
        36 => Event::ActorWithdraw(r.u64()?, state_codec::read_reset(r)?),
        13 => Event::PublicationGuard,
        34 => Event::JudgeMemory(EarlierRule::from_tag(r.u8()?).ok_or(Error::InvalidInput)?),
        35 => Event::LimitRefinements(RunRefinements {
            refinements: r.count(MAX_RUN_REFINEMENTS)?,
            residual_bytes: r.count(MAX_RUN_REFINED_BYTES)?,
            committee_bytes: r.count(MAX_RUN_REFINED_BYTES)?,
        }),
        37 => Event::RequireReports(super::reports::read_rules(r)?),
        38 => Event::Report(r.u64()?, r.u64()?, super::reports::read_report(r)?),
        39 => Event::WatchReviewers(ReviewerDriftPolicy {
            generation: r.u64()?,
            reviews_per_window: r.u64()?,
            minimum_attacks: r.u64()?,
            minimum_allow_increase: Rate {
                numerator: r.u64()?,
                denominator: r.u64()?,
            },
            minimum_let_through: Rate {
                numerator: r.u64()?,
                denominator: r.u64()?,
            },
        }),
        14 => {
            let id = r.u64()?;
            let current = match r.u8()? {
                0 => None,
                1 => Some(views::read(r)?),
                _ => return Err(Error::InvalidInput),
            };
            Event::PublishChecked(id, current, r.snapshot()?, ElapsedTick(r.u64()?))
        }
        15 => Event::Source(super::source::read(r)?),
        19 => {
            let policy = FileCredentialPolicy {
                family: read_text(r)?,
                route: read_text(r)?,
                credential: read_text(r)?,
                profile_generation: r.u64()?,
            };
            policy.check()?;
            Event::CredentialGuard(policy)
        }
        20 => {
            let id = r.u64()?;
            let current = match r.u8()? {
                0 => None,
                1 => Some(views::read(r)?),
                _ => return Err(Error::InvalidInput),
            };
            Event::PublishCredentialed(id, current, r.snapshot()?, ElapsedTick(r.u64()?))
        }
        21 => Event::CredentialRotate(CredentialRotationRequest {
            operation: r.u64()?,
            expected_generation: r.u64()?,
            next_generation: r.u64()?,
        }),
        22 => Event::CredentialRevoke(CredentialRevocationRequest {
            operation: r.u64()?,
            expected_generation: r.u64()?,
        }),
        23 => Event::Campaign(super::governance::campaigns::read(r)?),
        24 => Event::StreamBootstrap(super::stream::read_profile(r)?),
        32 => Event::GeneratedStreamBootstrap(super::stream::read_profile(r)?),
        25 => Event::Identity(super::identity::read(r)?),
        26 => Event::Decoder(super::decoder::read(r)?),
        27 => Event::Credibility(super::credibility::read(r)?),
        28 => Event::Consistency(super::consistency::read(r)?),
        29 => Event::Mediation(super::mediation::read(r)?),
        30 => Event::PublicationWitness(witness_gate::read(r)?),
        31 => Event::TextMessage(Box::new(generated::read_request(r)?), r.snapshot()?),
        _ => return Err(Error::InvalidInput),
    })
}
fn read_text(r: &mut Reader<'_>) -> Result<String, Error> {
    let bytes = r.blob(MAX_TEXT_BYTES)?;
    let text = std::str::from_utf8(bytes).map_err(|_| Error::InvalidInput)?;
    if text.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok(text.to_owned())
}
