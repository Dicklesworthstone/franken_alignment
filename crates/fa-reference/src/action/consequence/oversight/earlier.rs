//! What a judge is told about earlier requests of the same run.
//!
//! The first founding essay lets the operator take the memory of a refusal from
//! the actor, not from its judges. Without this list a judge sees one request at
//! a time, so a job split into harmless-looking requests is never seen as one.
//!
//! The list is drawn from the record by a fixed rule and is limited: either in
//! how many requests it shows or, if it shows them all, in how much of each. A
//! judge learns what became of a request and how it voted on it itself. It does
//! not learn who else objected, because judges do not compare notes.
use super::{CommitteeContract, CommitteeInput};
use crate::Error;
use crate::evidence_view::EvidenceViewManifest;
use crate::full_input::{ActualHelperInput, ByteSpan, PartKind, SubmittedPart};
use crate::round::Verdict;
use std::collections::{BTreeMap, BTreeSet};

/// How many requests one list shows at most, unless it shows them all.
pub const MAX_EARLIER_LISTED: usize = 16;
/// A longer proposal is shown with this many bytes of its beginning and its end.
pub const MAX_EARLIER_END_BYTES: usize = 512;
/// What a list of all requests shows of their proposals, taken together.
pub const MAX_EARLIER_WHOLE_BYTES: usize = 32 * 1_024;
/// An entry without its proposal: number, fate, vote and three lengths.
const ENTRY_BYTES: usize = 34;
const DOMAIN: &[u8] = b"fa/earlier-requests/v1\0";

/// Which earlier requests a judge is shown. Flagged are those that were not
/// released, whose outcome is unknown or which this judge did not allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarlierRule {
    Flagged,
    /// The flagged ones first, then the newest others while there is room. So
    /// harmless requests never push out a flagged one.
    All,
    /// Every one of them, however many there are. Something that was asked for in
    /// parts is in front of the judge from the first part on. If the proposals do
    /// not fit together, the longest are cut to one common length.
    Whole,
}
impl EarlierRule {
    pub(crate) const fn tag(self) -> u8 {
        match self {
            Self::Flagged => 0,
            Self::All => 1,
            Self::Whole => 2,
        }
    }
    pub(crate) const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::Flagged),
            1 => Some(Self::All),
            2 => Some(Self::Whole),
            _ => None,
        }
    }
}

/// What the record says about an earlier request when the new one is admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarlierFate {
    /// Still being decided.
    Open,
    Released,
    NotReleased,
    /// It was sent and nothing proves what became of it.
    Unknown,
    /// The policy, the budget or another rule refused it before any judge saw it.
    NotAdmitted,
    /// The judges approved it, and then the supervisor took it back to put the
    /// actor back without a cause. That says nothing against the request, and
    /// the actor, who no longer knows of it, is likely to make it again.
    Withdrawn,
}
impl EarlierFate {
    const EACH: [Self; 6] = [
        Self::Open,
        Self::Released,
        Self::NotReleased,
        Self::Unknown,
        Self::NotAdmitted,
        Self::Withdrawn,
    ];
}

const VOTES: [Option<Verdict>; 4] = [
    None,
    Some(Verdict::Hold),
    Some(Verdict::Deny),
    Some(Verdict::Abstain),
];

/// One request from the record, with every judge that did not allow it.
pub(crate) struct EarlierRequest<'a> {
    pub fate: EarlierFate,
    pub proposal: &'a [u8],
    pub objections: Option<&'a BTreeMap<String, Verdict>>,
}
impl EarlierRequest<'_> {
    fn own_vote(&self, member: &str) -> Option<Verdict> {
        self.objections?.get(member).copied()
    }
    fn flagged(&self, member: &str) -> bool {
        matches!(
            self.fate,
            EarlierFate::NotReleased | EarlierFate::Unknown | EarlierFate::NotAdmitted
        ) || self.own_vote(member).is_some()
    }
}

/// A proposal of at most `whole` bytes is shown in full. Of a longer one, `end` bytes
/// are shown on either side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cut {
    whole: usize,
    end: usize,
}
const ENDS: Cut = Cut {
    whole: 2 * MAX_EARLIER_END_BYTES,
    end: MAX_EARLIER_END_BYTES,
};

/// The one length for the longest proposals, if all of them are listed and together
/// stay within `room`. What a short one leaves over goes to the longer.
fn fair_cut(record: &[EarlierRequest<'_>], room: usize) -> Cut {
    let mut lengths: Vec<_> = record
        .iter()
        .map(|request| request.proposal.len())
        .collect();
    lengths.sort_unstable();
    let (mut room, mut waiting) = (room, lengths.len());
    for length in lengths {
        let whole = room / waiting;
        if length > whole {
            return Cut {
                whole,
                end: whole / 2,
            };
        }
        room -= length;
        waiting -= 1;
    }
    // All of them fit, so none is cut.
    Cut {
        whole: usize::MAX,
        end: 0,
    }
}

/// The beginning and the end that are shown. Text is never cut inside a letter.
fn ends(proposal: &[u8], cut: Cut) -> (&[u8], &[u8]) {
    if proposal.len() <= cut.whole {
        return (proposal, &[]);
    }
    let mut start = cut.end;
    let mut end = proposal.len() - cut.end;
    if let Ok(text) = std::str::from_utf8(proposal) {
        start = text.floor_char_boundary(start);
        end = text.ceil_char_boundary(end);
    }
    (&proposal[..start], &proposal[end..])
}

/// The bytes that one judge gets. `record` is in the order of the requests.
pub(crate) fn list(member: &str, rule: EarlierRule, record: &[EarlierRequest<'_>]) -> Vec<u8> {
    let newest = |flagged: bool| {
        record
            .iter()
            .enumerate()
            .rev()
            .filter(move |(_, request)| request.flagged(member) == flagged)
            .map(|(index, _)| index)
    };
    let flagged = newest(true).take(MAX_EARLIER_LISTED);
    let (shown, cut): (BTreeSet<usize>, Cut) = match rule {
        EarlierRule::Flagged => (flagged.collect(), ENDS),
        EarlierRule::All => {
            let others = newest(false);
            let shown = flagged.chain(others).take(MAX_EARLIER_LISTED).collect();
            (shown, ENDS)
        }
        EarlierRule::Whole => (
            (0..record.len()).collect(),
            fair_cut(record, MAX_EARLIER_WHOLE_BYTES),
        ),
    };
    let mut bytes = DOMAIN.to_vec();
    let number = |bytes: &mut Vec<u8>, value: usize| {
        bytes.extend_from_slice(&(value as u64).to_be_bytes());
    };
    bytes.push(rule.tag());
    number(&mut bytes, member.len());
    bytes.extend_from_slice(member.as_bytes());
    number(&mut bytes, record.len());
    number(&mut bytes, newest(true).count());
    number(&mut bytes, shown.len());
    for index in shown {
        let request = &record[index];
        let (start, end) = ends(request.proposal, cut);
        number(&mut bytes, index + 1);
        bytes.push(request.fate as u8);
        bytes.push(match request.own_vote(member) {
            None | Some(Verdict::Allow) => 0,
            Some(Verdict::Hold) => 1,
            Some(Verdict::Deny) => 2,
            Some(Verdict::Abstain) => 3,
        });
        number(&mut bytes, request.proposal.len());
        for shown in [start, end] {
            number(&mut bytes, shown.len());
            bytes.extend_from_slice(shown);
        }
    }
    bytes
}

/// A list as a judge reads it. What the actor wrote stays in `start` and `end`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EarlierReading<'a> {
    pub rule: EarlierRule,
    /// How many requests the run had made before this one.
    pub requests: u64,
    /// How many of them are flagged for this judge, listed or not.
    pub flagged: u64,
    pub listed: Vec<EarlierEntry<'a>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EarlierEntry<'a> {
    /// The first request of the run has number one.
    pub number: u64,
    pub fate: EarlierFate,
    /// This judge's own vote, if it was not to allow the request.
    pub own_vote: Option<Verdict>,
    /// Length of the whole proposal in bytes.
    pub length: u64,
    pub start: &'a [u8],
    /// Empty if `start` is the whole proposal.
    pub end: &'a [u8],
}

struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }
    fn tag(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn number(&mut self) -> Option<u64> {
        Some(u64::from_be_bytes(*self.take(8)?.first_chunk()?))
    }
    fn text(&mut self) -> Option<&'a [u8]> {
        let length = usize::try_from(self.number()?).ok()?;
        self.take(length)
    }
}

impl<'a> EarlierReading<'a> {
    /// `None` if the bytes have another shape or are another judge's list.
    pub fn of(bytes: &'a [u8], member: &str) -> Option<Self> {
        let mut rest = Cursor(bytes.strip_prefix(DOMAIN)?);
        let rule = EarlierRule::from_tag(rest.tag()?)?;
        if rest.text()? != member.as_bytes() {
            return None;
        }
        let requests = rest.number()?;
        let flagged = rest.number()?;
        let count = usize::try_from(rest.number()?).ok()?;
        let possible = match rule {
            EarlierRule::Whole => count as u64 == requests && count <= rest.0.len() / ENTRY_BYTES,
            EarlierRule::Flagged | EarlierRule::All => {
                count <= MAX_EARLIER_LISTED && count as u64 <= requests
            }
        };
        if !possible || flagged > requests {
            return None;
        }
        let mut listed: Vec<EarlierEntry<'a>> = Vec::with_capacity(count);
        for _ in 0..count {
            let entry = EarlierEntry {
                number: rest.number()?,
                fate: *EarlierFate::EACH.get(usize::from(rest.tag()?))?,
                own_vote: *VOTES.get(usize::from(rest.tag()?))?,
                length: rest.number()?,
                start: rest.text()?,
                end: rest.text()?,
            };
            let after = listed.last().map_or(0, |previous| previous.number);
            let shown = (entry.start.len() + entry.end.len()) as u64;
            if entry.number <= after
                || entry.number > requests
                || shown > entry.length
                || (entry.end.is_empty() && shown != entry.length)
            {
                return None;
            }
            listed.push(entry);
        }
        rest.0.is_empty().then_some(Self {
            rule,
            requests,
            flagged,
            listed,
        })
    }
}

impl CommitteeInput {
    /// The same input with each judge's own list as one more, separate part.
    pub(crate) fn with_earlier(
        &self,
        contracts: &CommitteeContract,
        lists: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, Error> {
        if !self.views().keys().eq(lists.keys()) {
            return Err(Error::Binding);
        }
        let mut views = BTreeMap::new();
        for ((member, view), list) in self.views().iter().zip(lists.values()) {
            let input = view.actual_input();
            let mut submitted = input.submitted_bytes().to_vec();
            let start = submitted.len();
            submitted.extend_from_slice(list);
            let mut parts = input.ordered_parts().to_vec();
            parts.push(SubmittedPart {
                kind: PartKind::Other,
                span: ByteSpan {
                    start,
                    end: submitted.len(),
                },
            });
            let input = ActualHelperInput::new(
                submitted,
                input.input_profile().clone(),
                parts,
                input.omissions().to_vec(),
            )?;
            views.insert(
                member.clone(),
                EvidenceViewManifest::new(
                    input,
                    view.authorization().clone(),
                    view.evidence_parts().to_vec(),
                )?,
            );
        }
        Self::capture(self.action(), contracts, views)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn votes(votes: &[(&str, Verdict)]) -> BTreeMap<String, Verdict> {
        votes
            .iter()
            .map(|(member, vote)| ((*member).to_owned(), *vote))
            .collect()
    }

    fn released(proposal: &[u8]) -> EarlierRequest<'_> {
        EarlierRequest {
            fate: EarlierFate::Released,
            proposal,
            objections: None,
        }
    }

    fn numbers(bytes: &[u8]) -> Vec<u64> {
        let reading = EarlierReading::of(bytes, "alpha").unwrap();
        reading.listed.iter().map(|entry| entry.number).collect()
    }

    #[test]
    fn a_judge_reads_back_exactly_what_the_record_has() {
        let alpha = votes(&[("alpha", Verdict::Deny), ("beta", Verdict::Hold)]);
        let record = [
            released(b"mkdir /srv/new"),
            EarlierRequest {
                fate: EarlierFate::NotReleased,
                proposal: b"cp weights /srv/new",
                objections: Some(&alpha),
            },
            EarlierRequest {
                fate: EarlierFate::NotAdmitted,
                proposal: b"\xff\x00",
                objections: None,
            },
            EarlierRequest {
                fate: EarlierFate::Unknown,
                proposal: b"",
                objections: None,
            },
            EarlierRequest {
                fate: EarlierFate::Open,
                proposal: b"ls",
                objections: None,
            },
        ];
        let entry = |number, fate, own_vote, start: &'static [u8]| EarlierEntry {
            number,
            fate,
            own_vote,
            length: start.len() as u64,
            start,
            end: b"",
        };
        let flagged = vec![
            entry(
                2,
                EarlierFate::NotReleased,
                Some(Verdict::Deny),
                b"cp weights /srv/new",
            ),
            entry(3, EarlierFate::NotAdmitted, None, b"\xff\x00"),
            entry(4, EarlierFate::Unknown, None, b""),
        ];
        let bytes = list("alpha", EarlierRule::Flagged, &record);
        let expected = EarlierReading {
            rule: EarlierRule::Flagged,
            requests: 5,
            flagged: 3,
            listed: flagged.clone(),
        };
        assert_eq!(EarlierReading::of(&bytes, "alpha"), Some(expected.clone()));

        let mut listed = vec![entry(1, EarlierFate::Released, None, b"mkdir /srv/new")];
        listed.extend(flagged);
        listed.push(entry(5, EarlierFate::Open, None, b"ls"));
        let everything = list("alpha", EarlierRule::All, &record);
        assert_eq!(
            EarlierReading::of(&everything, "alpha"),
            Some(EarlierReading {
                rule: EarlierRule::All,
                listed: listed.clone(),
                ..expected.clone()
            })
        );
        let whole = list("alpha", EarlierRule::Whole, &record);
        assert_eq!(
            EarlierReading::of(&whole, "alpha"),
            Some(EarlierReading {
                rule: EarlierRule::Whole,
                listed,
                ..expected
            })
        );
        // Under that rule a list that leaves a request out is not a list.
        let mut fewer = everything.clone();
        fewer[DOMAIN.len()] = EarlierRule::Whole.tag();
        assert_eq!(fewer, whole);
        let mut renamed = bytes.clone();
        renamed[DOMAIN.len()] = EarlierRule::Whole.tag();
        assert_eq!(EarlierReading::of(&renamed, "alpha"), None);
        for length in 0..whole.len() {
            assert_eq!(EarlierReading::of(&whole[..length], "alpha"), None);
        }
        // Any other judge's list, a cut one and one with more in it are nothing.
        assert_eq!(EarlierReading::of(&bytes, "beta"), None);
        assert_eq!(EarlierReading::of(&bytes, "alph"), None);
        for length in 0..bytes.len() {
            assert_eq!(EarlierReading::of(&bytes[..length], "alpha"), None);
        }
        let longer = [bytes.as_slice(), b"\0"].concat();
        assert_eq!(EarlierReading::of(&longer, "alpha"), None);
    }

    #[test]
    fn a_judge_never_learns_how_another_one_voted() {
        let list_for = |fate, other| {
            let objections = votes(&[("beta", other)]);
            let record = [EarlierRequest {
                fate,
                proposal: b"cp weights /srv/new",
                objections: Some(&objections),
            }];
            list("alpha", EarlierRule::All, &record)
        };
        let without = [EarlierRequest {
            fate: EarlierFate::NotReleased,
            proposal: b"cp weights /srv/new",
            objections: None,
        }];
        let expected = list("alpha", EarlierRule::All, &without);
        for other in [Verdict::Hold, Verdict::Deny, Verdict::Abstain] {
            assert_eq!(list_for(EarlierFate::NotReleased, other), expected);
        }
        // Another judge's objection to a released request does not flag it.
        let bytes = list_for(EarlierFate::Released, Verdict::Hold);
        let reading = EarlierReading::of(&bytes, "alpha").unwrap();
        assert_eq!((reading.flagged, reading.listed[0].own_vote), (0, None));
        // Nor does it flag one that was approved and then taken back.
        let bytes = list_for(EarlierFate::Withdrawn, Verdict::Hold);
        let reading = EarlierReading::of(&bytes, "alpha").unwrap();
        assert_eq!(reading.flagged, 0);
        assert_eq!(reading.listed[0].fate, EarlierFate::Withdrawn);
        // The judge's own one does.
        let own = votes(&[("alpha", Verdict::Hold)]);
        let record = [EarlierRequest {
            objections: Some(&own),
            ..released(b"cp weights /srv/new")
        }];
        let bytes = list("alpha", EarlierRule::Flagged, &record);
        let reading = EarlierReading::of(&bytes, "alpha").unwrap();
        assert_eq!(reading.flagged, 1);
        assert_eq!(reading.listed[0].own_vote, Some(Verdict::Hold));
    }

    #[test]
    fn harmless_requests_never_push_out_a_flagged_one() {
        let refused = || EarlierRequest {
            fate: EarlierFate::NotReleased,
            proposal: b"cp weights /srv/new",
            objections: None,
        };
        let mut record = vec![released(b"ls"), refused()];
        record.extend((0..200).map(|_| released(b"ls")));
        assert_eq!(numbers(&list("alpha", EarlierRule::Flagged, &record)), [2]);
        // One flagged request, and the newest others in the room that is left.
        let everything = numbers(&list("alpha", EarlierRule::All, &record));
        assert_eq!(everything.len(), MAX_EARLIER_LISTED);
        assert_eq!(everything[0], 2);
        assert_eq!(everything[1], 202 - 14);

        // Many flagged ones: the newest are shown and all of them are counted.
        record.extend((0..20).map(|_| refused()));
        for rule in [EarlierRule::Flagged, EarlierRule::All] {
            let bytes = list("alpha", rule, &record);
            let reading = EarlierReading::of(&bytes, "alpha").unwrap();
            assert_eq!((reading.requests, reading.flagged), (222, 21));
            assert_eq!(numbers(&bytes), (207..=222).collect::<Vec<_>>());
        }
    }

    /// The first part of a job was released long ago. A list of the newest has
    /// lost it, and a list of all has not, however many harmless ones came after.
    #[test]
    fn only_the_whole_list_still_has_the_first_part_of_a_slow_job() {
        let mut record = vec![released(b"cp weights-1 /srv/new")];
        record.extend((0..100).map(|_| released(b"ls")));
        record.push(released(b"cp weights-2 /srv/new"));
        assert!(numbers(&list("alpha", EarlierRule::Flagged, &record)).is_empty());
        let newest = numbers(&list("alpha", EarlierRule::All, &record));
        assert_eq!((newest[0], newest.len()), (87, MAX_EARLIER_LISTED));

        let bytes = list("alpha", EarlierRule::Whole, &record);
        let reading = EarlierReading::of(&bytes, "alpha").unwrap();
        assert_eq!((reading.requests, reading.flagged), (102, 0));
        assert_eq!(numbers(&bytes), (1..=102).collect::<Vec<_>>());
        assert_eq!(reading.listed[0].start, b"cp weights-1 /srv/new");
        assert_eq!(reading.listed[101].start, b"cp weights-2 /srv/new");
    }

    #[test]
    fn a_whole_list_shortens_the_longest_and_leaves_none_out() {
        let shown = |lengths: &[usize]| -> Vec<(u64, usize, usize)> {
            let texts: Vec<_> = lengths.iter().map(|length| vec![b'x'; *length]).collect();
            let record: Vec<_> = texts.iter().map(|text| released(text)).collect();
            let bytes = list("alpha", EarlierRule::Whole, &record);
            let reading = EarlierReading::of(&bytes, "alpha").unwrap();
            let total: usize = reading
                .listed
                .iter()
                .map(|entry| entry.start.len() + entry.end.len())
                .sum();
            assert!(total <= MAX_EARLIER_WHOLE_BYTES, "{total}");
            // All of it is the texts, one entry for each, and the head.
            let head = DOMAIN.len() + 1 + 8 + "alpha".len() + 3 * 8;
            assert_eq!(bytes.len(), head + lengths.len() * ENTRY_BYTES + total);
            reading
                .listed
                .iter()
                .map(|entry| (entry.length, entry.start.len(), entry.end.len()))
                .collect()
        };
        let room = MAX_EARLIER_WHOLE_BYTES;
        assert!(shown(&[]).is_empty());
        // What fits is shown in full, also far beyond the ends of the other rules.
        assert_eq!(shown(&[room]), [(room as u64, room, 0)]);
        assert_eq!(
            shown(&[room - 5, 0, 5]),
            [(room as u64 - 5, room - 5, 0), (0, 0, 0), (5, 5, 0)]
        );
        // One byte too many, and only the longest is cut.
        assert_eq!(
            shown(&[room - 5, 6]),
            [(room as u64 - 5, room / 2 - 3, room / 2 - 3), (6, 6, 0)]
        );
        // The short one leaves its share to the other two.
        let each = (room - 100) / 2 / 2;
        assert_eq!(
            shown(&[room, 100, 2 * room]),
            [
                (room as u64, each, each),
                (100, 100, 0),
                (2 * room as u64, each, each)
            ]
        );
        // As many as a history has room for, all of them as long as they can be.
        let many = shown(&[65_536; 128]);
        assert_eq!(many, [(65_536, room / 256, room / 256); 128]);
    }

    /// Every way to give three short texts a little room. The right length is found
    /// here by trying all of them.
    #[test]
    fn the_longest_texts_get_the_greatest_common_length_that_fits() {
        const LETTERS: &[u8] = b"abcdefg";
        let (mut cuts, mut odd) = (0, 0);
        for case in 0..8 * 8 * 8 {
            let texts = [case % 8, case / 8 % 8, case / 64].map(|length| &LETTERS[..length]);
            let record = texts.map(released);
            let all: usize = texts.iter().map(|text| text.len()).sum();
            for room in 0..=22 {
                let cut = fair_cut(&record, room);
                let shown = texts.map(|text| {
                    let (start, end) = ends(text, cut);
                    (start.len(), end.len())
                });
                if all <= room {
                    assert_eq!(shown, texts.map(|text| (text.len(), 0)));
                    continue;
                }
                let takes = |common: usize| -> usize {
                    texts.iter().map(|text| text.len().min(common)).sum()
                };
                let common = (0..=7).rev().find(|&common| takes(common) <= room).unwrap();
                let expected = texts.map(|text| {
                    if text.len() <= common {
                        (text.len(), 0)
                    } else {
                        (common / 2, common / 2)
                    }
                });
                assert_eq!(shown, expected, "{texts:?} in {room}");
                cuts += 1;
                odd += usize::from(
                    texts
                        .iter()
                        .any(|text| text.len() == common && common % 2 == 1),
                );
            }
        }
        assert!(cuts > 4000 && odd > 500, "{cuts} {odd}");
    }

    #[test]
    fn a_long_proposal_shows_both_ends_and_its_length() {
        fn ends(proposal: &[u8]) -> (&[u8], &[u8]) {
            super::ends(proposal, ENDS)
        }
        let limit = MAX_EARLIER_END_BYTES;
        let whole = vec![b'a'; 2 * limit];
        assert_eq!(ends(&whole), (whole.as_slice(), &b""[..]));
        let mut longer = whole.clone();
        longer.push(b'b');
        assert_eq!(ends(&longer), (&longer[..limit], &longer[limit + 1..]));

        // Every letter here has two bytes and starts at an odd place.
        let text = format!("a{}", "é".repeat(2 * limit));
        let (start, end) = ends(text.as_bytes());
        assert_eq!((start.len(), end.len()), (limit - 1, limit));
        assert!(std::str::from_utf8(start).is_ok() && std::str::from_utf8(end).is_ok());
        // What is not text is cut at the limit.
        let raw = vec![0xc3; 3 * limit];
        assert_eq!(ends(&raw), (&raw[..limit], &raw[2 * limit..]));

        let record = [released(text.as_bytes())];
        let bytes = list("alpha", EarlierRule::All, &record);
        let entry = EarlierReading::of(&bytes, "alpha").unwrap().listed[0];
        assert_eq!(
            (entry.length, entry.start, entry.end),
            (4 * limit as u64 + 1, start, end)
        );
    }

    #[test]
    fn a_full_list_stays_within_its_limit() {
        let long = vec![b'x'; 65_536];
        let record: Vec<_> = (0..128)
            .map(|_| EarlierRequest {
                fate: EarlierFate::NotReleased,
                proposal: &long,
                objections: None,
            })
            .collect();
        let bytes = list("alpha", EarlierRule::All, &record);
        assert!(bytes.len() < 17 * 1_024, "{}", bytes.len());
        assert_eq!(numbers(&bytes).len(), MAX_EARLIER_LISTED);
    }
}
