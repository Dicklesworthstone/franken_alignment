//! Files that a source of evidence writes for the last check before something is sent, damaged in
//! thousands of ways: a sign of life, the changes of its world, and what it saw.
//!
//! The formats of the first two are read a second time here, from their description. The parsers
//! have to take and to refuse the same files and to read the same in them. In the third one this
//! is done for everything around the observations. The observations have to come back unchanged.
//! So has the bundle, a file with all three, which nobody reads a second time here.
#![cfg(unix)]
#[path = "support/hostile.rs"]
mod hostile;

use fa_reference::Error;
use fa_reference::action::{ElapsedTick, Purpose, Scope};
use fa_reference::action::consequence::delivery::persistent::observed::publication::capture::heartbeat::{
    PUBLICATION_HEARTBEAT_BYTES, feed::{MAX_FEED_BYTES, MAX_FEED_RECORDS, PublicationFeedBatch},
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::capture::{
    FileCaptureIdentity, FilePublicationCapture, MAX_CAPTURE_BYTES,
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::witnesses::producer::{
    PublicationProducerImage, PublicationProducerProfile,
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::witnesses::{
    FilePublicationInputs, FileWitnessInput, MAX_PUBLICATION_PACKET_BYTES,
};
use fa_reference::action::consequence::delivery::publication_gate::changes::freshness::PublicationHeartbeat;
use fa_reference::action::consequence::delivery::publication_gate::changes::{
    PublicationChange, PublicationInputCut,
};
use fa_reference::full_input::{
    ActualHelperInput, ByteSpan, InputProfileBinding, PartKind, SubmittedPart,
};
use fa_reference::product_frontier::{
    FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use fa_reference::witness::refinement::index::routing::WitnessChange;
use fa_reference::witness::{AdapterDomainInput, DomainClosure, DomainProjection, SnapshotEntry};
use hostile::*;

/// The second reader. `None` if the file ends too early.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (first, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(first)
    }

    fn number(&mut self) -> Option<u64> {
        Some(u64::from_be_bytes(self.bytes(8)?.try_into().ok()?))
    }

    /// A name is never zero.
    fn name(&mut self) -> Option<u64> {
        self.number().filter(|name| *name != 0)
    }

    fn length(&mut self, most: usize) -> Option<usize> {
        let length = u32::from_be_bytes(self.bytes(4)?.try_into().ok()?) as usize;
        (length <= most).then_some(length)
    }

    fn block(&mut self, most: usize) -> Option<&'a [u8]> {
        let length = self.length(most)?;
        self.bytes(length)
    }

    fn domain(&mut self) -> Option<DomainProjection> {
        let (id, epoch) = (self.number()?, self.number()?);
        let key = ProjectionKey {
            source: self.number()?,
            branch: self.number()?,
            projection: self.number()?,
            source_epoch: self.number()?,
        };
        Some(DomainProjection::new(id, epoch, key))
    }
}

fn whole(numbers: &[u64]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_be_bytes())
        .collect()
}

/// Both readers take the file and read the same, or both refuse it.
fn same<T: PartialEq>(read: Option<T>, parsed: Result<T, Error>) -> Result<Answer, String> {
    match (parsed, read) {
        (Ok(parsed), Some(read)) if parsed == read => Ok(Answer::Taken),
        (Ok(_), Some(_)) => Err("it understood something else than it was sent".to_owned()),
        (Ok(_), None) => Err("it took a file that is not allowed".to_owned()),
        (Err(error), Some(_)) => Err(format!("it refused a file that is allowed: {error:?}")),
        (Err(error), None) => Ok(Answer::Refused(reason(&error))),
    }
}

fn sign_of_life(rest: &mut Rest<'_>) -> Option<PublicationHeartbeat> {
    Some(PublicationHeartbeat {
        source: rest.name()?,
        clock_domain: rest.name()?,
        generation: rest.name()?,
        through: rest.number()?,
        produced_at: ElapsedTick(rest.number()?),
    })
}

#[test]
fn a_sign_of_life() {
    assert_eq!(PUBLICATION_HEARTBEAT_BYTES, 8 + 5 * 8);
    let read = |file: &[u8]| {
        let mut rest = Rest(file.strip_prefix(b"FAPHBT01")?);
        let alive = sign_of_life(&mut rest)?;
        rest.0.is_empty().then_some(alive)
    };
    withstands(
        &Target {
            name: "heartbeat_file",
            valid: &|dice| {
                let mut file = b"FAPHBT01".to_vec();
                let names = [dice.number(), dice.number(), dice.number()];
                file.extend(whole(&names));
                file.extend(whole(&[dice.number() - 1, dice.number() - 1]));
                file
            },
            json: false,
            mend: no_header,
            judge: &|file| same(read(file), PublicationHeartbeat::from_bytes(file)),
        },
        &["Binding", "Incomplete", "InvalidInput", "Limit"],
    );
}

type Changes = (PublicationHeartbeat, u64, Vec<PublicationChange>);

/// `faithful` is false for a reader that overlooks a missing change.
fn changes(file: &[u8], faithful: bool) -> Option<Changes> {
    let mut rest = Rest(file.strip_prefix(b"FAPFEED1")?);
    let alive = sign_of_life(&mut rest)?;
    let after = rest.number()?;
    let count = rest.length(MAX_FEED_RECORDS)?;
    let mut records = Vec::new();
    for _ in 0..count {
        let (source, sequence) = (rest.number()?, rest.number()?);
        let change = match rest.bytes(1)?[0] {
            0 => WitnessChange::Key {
                domain: rest.domain()?,
                key: rest.number()?,
            },
            1 => WitnessChange::Range {
                domain: rest.domain()?,
                start: rest.number()?,
                end: rest.number()?,
            },
            2 => WitnessChange::Domain {
                domain: rest.domain()?,
            },
            3 => WitnessChange::All,
            _ => return None,
        };
        records.push(PublicationChange {
            source,
            sequence,
            change,
        });
    }
    // One source, and every change after the given one up to the last one that it knows.
    let through = u128::from(after) + count as u128;
    let complete = u128::from(alive.through) == through
        && (1..)
            .zip(&records)
            .all(|(place, record)| u128::from(record.sequence) == u128::from(after) + place);
    let allowed = rest.0.is_empty()
        && file.len() <= MAX_FEED_BYTES
        && records.iter().all(|record| record.source == alive.source)
        && (complete || !faithful);
    allowed.then_some((alive, after, records))
}

fn file_of_changes(dice: &mut Dice) -> Vec<u8> {
    let source = dice.number();
    let after = dice.number() - 1;
    let count = (dice.below(5) as u64).min(u64::MAX - after);
    let mut file = b"FAPFEED1".to_vec();
    file.extend(whole(&[source, dice.number(), dice.number()]));
    file.extend(whole(&[after + count, dice.number() - 1, after]));
    file.extend((count as u32).to_be_bytes());
    for place in 1..=count {
        file.extend(whole(&[source, after + place]));
        let kind = dice.below(4);
        file.push(kind as u8);
        // A domain is six numbers.
        for _ in 0..[7, 8, 6, 0][kind] {
            file.extend(whole(&[dice.number() - 1]));
        }
    }
    file
}

fn judge_changes(parsed: Result<Changes, Error>, file: &[u8]) -> Result<Answer, String> {
    same(changes(file, true), parsed)
}

#[test]
fn the_changes_of_a_world() {
    let parse = |file: &[u8]| {
        let batch = PublicationFeedBatch::from_bytes(file)?;
        Ok((batch.heartbeat(), batch.after(), batch.records().to_vec()))
    };
    withstands(
        &Target {
            name: "change_file",
            valid: &file_of_changes,
            json: false,
            mend: no_header,
            judge: &|file| judge_changes(parse(file), file),
        },
        &["Binding", "Incomplete", "InvalidInput", "Limit"],
    );

    // As many changes as fit, and one more.
    for (count, allowed) in [(MAX_FEED_RECORDS, true), (MAX_FEED_RECORDS + 1, false)] {
        let mut file = b"FAPFEED1".to_vec();
        file.extend(whole(&[4, 5, 6, count as u64, 7, 0]));
        file.extend((count as u32).to_be_bytes());
        for sequence in 1..=count as u64 {
            file.extend(whole(&[4, sequence]));
            file.push(3);
        }
        assert_eq!(changes(&file, true).is_some(), allowed);
        assert_eq!(parse(&file).is_ok(), allowed, "{count}");
    }
}

#[test]
fn a_reader_that_overlooks_a_missing_change_is_found() {
    let found = attack(
        &Target {
            name: "faulty change_file",
            valid: &file_of_changes,
            json: false,
            mend: no_header,
            judge: &|file| judge_changes(changes(file, false).ok_or(Error::InvalidInput), file),
        },
        SEED,
        ROUNDS,
    )
    .expect_err("nobody noticed the fault");
    assert_eq!(found.what, "it took a file that is not allowed");
}

/// Something in a closed or open world, something that a judge has read, both or nothing.
fn observations(dice: &mut Dice) -> FilePublicationInputs {
    let structured = dice.one_in(2).then(|| {
        let key = ProjectionKey {
            source: dice.number(),
            branch: dice.number(),
            projection: dice.number(),
            source_epoch: dice.number(),
        };
        let end = TrustedClosingMarker {
            key,
            final_sequence: dice.number() - 1,
            marker_generation: dice.number(),
        };
        let mut frontiers = ProductFrontiers::new(1, 1).unwrap();
        if dice.one_in(2) {
            if end.final_sequence != 0 {
                frontiers
                    .accept_contiguous(key, FrontierStage::Authenticated, 1, end.final_sequence)
                    .unwrap();
            }
            frontiers.record_close(end).unwrap();
        }
        let closure = *dice.pick(&[
            DomainClosure::Unknown,
            DomainClosure::ConservativeSummary,
            DomainClosure::Closed(end),
        ]);
        let domain = DomainProjection::new(dice.number(), dice.number(), key);
        let mut last = 0;
        let entries = (0..dice.below(4))
            .map(|_| {
                last += 1 + dice.roll() % 1_000;
                SnapshotEntry::new(last, dice.number(), dice.bytes(12)).unwrap()
            })
            .collect();
        FileWitnessInput::new(
            dice.number(),
            dice.number(),
            dice.number(),
            AdapterDomainInput::new(domain, closure),
            entries,
            &frontiers,
        )
        .unwrap()
    });
    let opaque = dice.one_in(2).then(|| {
        let mut submitted = dice.bytes(12);
        submitted.push(b'?');
        let question = SubmittedPart {
            span: ByteSpan {
                start: 0,
                end: submitted.len(),
            },
            kind: PartKind::Question,
        };
        let profile = InputProfileBinding {
            profile_id: dice.number(),
            profile_bytes: b"profile".to_vec(),
            tokenizer_epoch: dice.number(),
            policy_epoch: dice.number(),
            model_epoch: dice.number(),
        };
        ActualHelperInput::new(submitted, profile, vec![question], Vec::new()).unwrap()
    });
    FilePublicationInputs::new(structured, opaque)
}

fn block(file: &mut Vec<u8>, bytes: &[u8]) {
    file.extend((bytes.len() as u32).to_be_bytes());
    file.extend_from_slice(bytes);
}

fn file_of_observations(dice: &mut Dice) -> Vec<u8> {
    let at_a_cut = dice.one_in(2);
    let mut file = if at_a_cut { b"FAPCAP02" } else { b"FAPCAP01" }.to_vec();
    file.extend(whole(&[dice.number() - 1, dice.number(), dice.number()]));
    if at_a_cut {
        file.extend(whole(&[dice.number(), dice.number() - 1]));
    }
    block(&mut file, &dice.bytes(40));
    block(&mut file, &observations(dice).to_bytes().unwrap());
    file
}

/// Where the observations start, if the file is long enough for that.
fn start_of_observations(file: &[u8]) -> Option<usize> {
    let numbers = if file.starts_with(b"FAPCAP02") { 5 } else { 3 };
    let mut rest = Rest(file);
    rest.bytes(8 + numbers * 8)?;
    rest.block(MAX_CAPTURE_BYTES)?;
    rest.bytes(4)?;
    Some(file.len() - rest.0.len())
}

fn correct_length(file: &mut [u8]) {
    if let Some(start) = start_of_observations(file) {
        let length = (file.len() - start) as u32;
        file[start - 4..start].copy_from_slice(&length.to_be_bytes());
    }
}

type Seen = (
    u64,
    FileCaptureIdentity,
    Option<PublicationInputCut>,
    Vec<u8>,
);

fn seen(file: &[u8]) -> Option<Seen> {
    let at_a_cut = file.starts_with(b"FAPCAP02");
    if !at_a_cut && !file.starts_with(b"FAPCAP01") {
        return None;
    }
    let mut rest = Rest(&file[8..]);
    let attempt = rest.number()?;
    let identity = FileCaptureIdentity {
        source: rest.name()?,
        generation: rest.name()?,
    };
    let cut = if at_a_cut {
        Some(PublicationInputCut {
            source: rest.name()?,
            through: rest.number()?,
        })
    } else {
        None
    };
    rest.block(MAX_CAPTURE_BYTES)?;
    let inputs = rest.block(MAX_PUBLICATION_PACKET_BYTES)?;
    let allowed = rest.0.is_empty()
        && file.len() <= MAX_CAPTURE_BYTES
        && FilePublicationInputs::from_bytes(inputs).is_ok();
    allowed.then(|| (attempt, identity, cut, inputs.to_vec()))
}

#[test]
fn what_a_source_saw() {
    withstands(
        &Target {
            name: "capture_file",
            valid: &file_of_observations,
            json: false,
            mend: |file| correct_length(file),
            judge: &|file| {
                let parsed = FilePublicationCapture::from_bytes(file).map(|capture| {
                    assert_eq!(capture.to_bytes().as_deref(), Ok(file));
                    let inputs = capture.inputs().to_bytes().unwrap();
                    (
                        capture.attempt(),
                        capture.identity(),
                        capture.input_cut(),
                        inputs,
                    )
                });
                same(seen(file), parsed)
            },
        },
        &["Binding", "Incomplete", "InvalidInput", "Limit"],
    );
}

#[test]
fn a_bundle_of_all_three() {
    withstands(
        &Target {
            name: "producer_file",
            valid: &|dice| {
                let profile = PublicationProducerProfile {
                    source: dice.number(),
                    scope: Scope {
                        tenant: dice.number(),
                        principal: dice.number(),
                        run: dice.number(),
                        branch: dice.number(),
                        authority: dice.number(),
                        purpose: Purpose::Effect,
                    },
                    feed: dice.number(),
                    clock_domain: dice.number(),
                    after: dice.roll() % 1_000,
                };
                let first = observations(dice);
                let mut image =
                    PublicationProducerImage::new(profile, first, ElapsedTick(0)).unwrap();
                // A world that would go back in time is refused and changes nothing.
                for tick in 1..=dice.below(4) as u64 {
                    let next = observations(dice);
                    let next = image.advance(image.generation(), next, ElapsedTick(tick));
                    image = next.unwrap_or(image);
                }
                image.to_bytes().unwrap()
            },
            json: false,
            mend: no_header,
            judge: &|file| {
                let image = match PublicationProducerImage::from_bytes(file) {
                    Ok(image) => image,
                    Err(error) => return Ok(Answer::Refused(reason(&error))),
                };
                let (profile, alive) = (image.profile(), image.batch().heartbeat());
                if image.to_bytes().as_deref() != Ok(file) {
                    return Err("it understood something else than it was sent".to_owned());
                }
                if (alive.source, alive.clock_domain) != (profile.feed, profile.clock_domain) {
                    return Err("it took the sign of life of somebody else".to_owned());
                }
                Ok(Answer::Taken)
            },
        },
        &["Binding", "Incomplete", "InvalidInput"],
    );
}
