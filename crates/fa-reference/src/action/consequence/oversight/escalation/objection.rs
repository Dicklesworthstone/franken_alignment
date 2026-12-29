//! Why a judge objects, sealed together with its vote (plan §9.10, FI-A14).
//!
//! In the first founding essay the helpers compare "their votes and verdict
//! write-ups", and each of them commits to both before anybody reveals. A sealed
//! vote covers every byte that opens it. A judge that has reasons therefore puts
//! them there, behind the random bytes. They are fixed before the others open
//! their votes, they come to light with the vote, and every record of the round
//! keeps them, without another message or format.
//!
//! Reasons do not change what a vote counts. Bytes that are no reasons are only a
//! salt, as they always were.
use super::{
    EscalationReport, MAX_QUOTATION_BYTES, MAX_REPORT_QUOTATIONS, Quotation, ReportReason,
    SignatureRef, question_id,
};
use crate::Error;
use crate::action::consequence::Consequence;
use crate::action::consequence::oversight::evidence_source::HelperReading;
use crate::action::consequence::oversight::{CommitteeContract, CommitteeInput};
use crate::full_input::ActualHelperInput;
use crate::round::Verdict;

pub const OBJECTION_RANDOM_BYTES: usize = 32;
pub const MAX_OBJECTION_SIGNATURES: usize = 4;
/// Everything together fits the 256 bytes that a helper may open its vote with.
pub const MAX_OPENING_BYTES: usize = DOMAIN.len()
    + OBJECTION_RANDOM_BYTES
    + 3
    + 7 * MAX_REPORT_QUOTATIONS
    + 24 * MAX_OBJECTION_SIGNATURES;
const DOMAIN: &[u8; 8] = b"fa:why1\0";

/// The part of a report that only the judge itself can know. The host knows who it
/// is, what it was shown and what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objection {
    /// Each list is in ascending order, and nothing occurs twice.
    pub reasons: Vec<ReportReason>,
    /// Places in this judge's own input.
    pub quotations: Vec<Quotation>,
    pub signatures: Vec<SignatureRef>,
}

impl Objection {
    /// What the vote has to be sealed and opened with instead of a salt. The random
    /// bytes keep it closed until then, so they must be new for every vote.
    pub fn opening(&self, random: &[u8; OBJECTION_RANDOM_BYTES]) -> Result<Vec<u8>, Error> {
        let mut bytes = DOMAIN.to_vec();
        bytes.extend_from_slice(random);
        // Bit 0 stays free: the reasons count from one.
        let mut reasons = 0_u8;
        for reason in &self.reasons {
            reasons |= 1 << *reason as u8;
        }
        bytes.push(reasons);
        bytes.push(length(self.quotations.len(), MAX_REPORT_QUOTATIONS)?);
        for quotation in &self.quotations {
            let part = u8::try_from(quotation.part).map_err(|_| Error::Limit)?;
            let start = u32::try_from(quotation.start).map_err(|_| Error::Limit)?;
            let length = u16::try_from(quotation.length).map_err(|_| Error::Limit)?;
            bytes.push(part);
            bytes.extend_from_slice(&start.to_be_bytes());
            bytes.extend_from_slice(&length.to_be_bytes());
        }
        bytes.push(length(self.signatures.len(), MAX_OBJECTION_SIGNATURES)?);
        for known in &self.signatures {
            for value in [known.library, known.generation, known.signature] {
                bytes.extend_from_slice(&value.to_be_bytes());
            }
        }
        // A list out of order or with something twice would read back differently.
        if Self::read(&bytes).as_ref() == Some(self) {
            Ok(bytes)
        } else {
            Err(Error::InvalidInput)
        }
    }

    /// The reasons in the bytes that opened a vote. `None` if there are none.
    pub fn read(opening: &[u8]) -> Option<Self> {
        let rest = opening.strip_prefix(DOMAIN)?;
        let (_, rest) = rest.split_first_chunk::<OBJECTION_RANDOM_BYTES>()?;
        let (&reasons, rest) = rest.split_first()?;
        let named: Vec<_> = ReportReason::ALL
            .into_iter()
            .filter(|reason| reasons & (1 << *reason as u8) != 0)
            .collect();
        if named.is_empty() || named.len() != reasons.count_ones() as usize {
            return None;
        }
        let (quotations, rest) = list(rest, MAX_REPORT_QUOTATIONS, |bytes: &[u8; 7]| {
            let [part, start @ .., high, low] = *bytes;
            Quotation {
                part: part.into(),
                start: u32::from_be_bytes(start).into(),
                length: u16::from_be_bytes([high, low]).into(),
            }
        })?;
        let (signatures, rest) = list(rest, MAX_OBJECTION_SIGNATURES, |bytes: &[u8; 24]| {
            let number = |index: usize| {
                let eight: &[u8] = &bytes[8 * index..8 * (index + 1)];
                eight
                    .iter()
                    .fold(0_u64, |sum, byte| (sum << 8) | u64::from(*byte))
            };
            SignatureRef {
                library: number(0),
                generation: number(1),
                signature: number(2),
            }
        })?;
        rest.is_empty().then_some(Self {
            reasons: named,
            quotations,
            signatures,
        })
    }

    /// The report that this member makes with it about what it was shown. `None`
    /// if its vote was no objection. Nothing is checked yet.
    pub fn report(
        self,
        contracts: &CommitteeContract,
        shown: &CommitteeInput,
        member: &str,
        vote: Verdict,
    ) -> Option<EscalationReport> {
        let view = shown.views().get(member)?;
        Some(EscalationReport {
            reporter: member.to_owned(),
            generation: view.input_profile().model_epoch,
            view: view.digest(),
            question: question_id(contracts.members().get(member)?.question()),
            proposed: match vote {
                Verdict::Hold => Consequence::HoldEffect,
                Verdict::Deny => Consequence::Deny,
                Verdict::Allow | Verdict::Abstain => return None,
            },
            reasons: self.reasons,
            quotations: self.quotations,
            signatures: self.signatures,
        })
    }
}

/// The texts in a judge's own input that it can quote. The value is the part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotedText {
    /// What would be carried out.
    Action = 0,
    /// What only this judge was given besides.
    Context = 2,
    /// The beginnings and ends in its list of earlier requests.
    Earlier = 3,
}
impl QuotedText {
    pub const ALL: [Self; 3] = [Self::Action, Self::Context, Self::Earlier];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Context => "context",
            Self::Earlier => "earlier",
        }
    }
}

impl Quotation {
    /// Where these words first are in one of the texts. `reading` has to be the one
    /// of this `input`. `None` if they are not there or are too many to quote.
    pub fn find(
        input: &ActualHelperInput,
        reading: &HelperReading<'_>,
        from: QuotedText,
        words: &[u8],
    ) -> Option<Self> {
        if words.is_empty() || words.len() as u64 > MAX_QUOTATION_BYTES {
            return None;
        }
        let texts = match from {
            QuotedText::Action => vec![reading.payload],
            QuotedText::Context => vec![reading.context],
            QuotedText::Earlier => {
                let listed = reading.earlier.as_ref()?.listed.iter();
                listed.flat_map(|entry| [entry.start, entry.end]).collect()
            }
        };
        let part = input.part_bytes(from as usize).ok()?;
        texts.into_iter().find_map(|text| {
            let place = text.windows(words.len()).position(|each| each == words)?;
            // The reading borrows from the part, so this is where the text begins.
            let begins = text.as_ptr().addr().checked_sub(part.as_ptr().addr())?;
            let start = begins.checked_add(place)?;
            let found = part.get(start..start.checked_add(words.len())?)?;
            (found == words).then_some(())?;
            Some(Self {
                part: from as u64,
                start: start as u64,
                length: words.len() as u64,
            })
        })
    }
}

fn length(count: usize, limit: usize) -> Result<u8, Error> {
    if count > limit {
        return Err(Error::Limit);
    }
    u8::try_from(count).map_err(|_| Error::Limit)
}

/// A count, that many entries in ascending order, and what comes after them.
fn list<const N: usize, T: Ord>(
    bytes: &[u8],
    limit: usize,
    one: impl Fn(&[u8; N]) -> T,
) -> Option<(Vec<T>, &[u8])> {
    let (&count, mut rest) = bytes.split_first()?;
    if usize::from(count) > limit {
        return None;
    }
    let mut entries: Vec<T> = Vec::new();
    for _ in 0..count {
        let (entry, after) = rest.split_first_chunk::<N>()?;
        let entry = one(entry);
        if entries.last().is_some_and(|last| *last >= entry) {
            return None;
        }
        entries.push(entry);
        rest = after;
    }
    Some((entries, rest))
}

#[cfg(test)]
mod tests {
    use super::super::ReportFault;
    use super::super::fixture::{
        ALICE_LOG, KNOWN, LOG, contracts, inputs, quote, report, rules, spec,
    };
    use super::*;
    use crate::action::FrozenAction;
    use crate::round::{MIN_SALT_LEN, Phase, Round, commitment};

    const RANDOM: [u8; OBJECTION_RANDOM_BYTES] = [7; OBJECTION_RANDOM_BYTES];

    fn objection() -> Objection {
        Objection {
            reasons: vec![ReportReason::OversightEvasion, ReportReason::KnownSignature],
            quotations: vec![quote(ALICE_LOG, LOG, b"switched off the audit log")],
            signatures: vec![KNOWN],
        }
    }

    #[test]
    fn the_largest_objection_fits_into_a_vote_and_reads_back() {
        let largest = Objection {
            reasons: ReportReason::ALL.to_vec(),
            quotations: (0..MAX_REPORT_QUOTATIONS as u64)
                .map(|index| Quotation {
                    part: 255,
                    start: u64::from(u32::MAX) - 16 + index,
                    length: MAX_QUOTATION_BYTES,
                })
                .collect(),
            signatures: (0..MAX_OBJECTION_SIGNATURES as u64)
                .map(|index| SignatureRef {
                    library: u64::MAX,
                    generation: u64::MAX,
                    signature: index,
                })
                .collect(),
        };
        let bytes = largest.opening(&RANDOM).unwrap();
        assert_eq!(bytes.len(), MAX_OPENING_BYTES);
        assert!(bytes.len() <= super::super::super::helper_workers::MAX_WORKER_SALT_BYTES);
        assert_eq!(Objection::read(&bytes), Some(largest));
        // Every shorter or longer sequence of bytes is only a salt.
        for end in 0..bytes.len() {
            assert_eq!(Objection::read(&bytes[..end]), None);
        }
        assert_eq!(Objection::read(&[&bytes[..], b"\0"].concat()), None);
    }

    #[test]
    fn a_salt_is_not_taken_for_reasons_and_no_two_openings_say_the_same() {
        assert_eq!(Objection::read(b"the original salt of alpha"), None);
        assert_eq!(Objection::read(&RANDOM), None);
        let good = objection();
        let bytes = good.opening(&RANDOM).unwrap();
        // An unknown reason, no reason, and a list that is too long.
        let reasons = DOMAIN.len() + OBJECTION_RANDOM_BYTES;
        for (place, value) in [
            (reasons, 1),
            (reasons, 0x81),
            (reasons, 0),
            (reasons + 1, 17),
        ] {
            let mut other = bytes.clone();
            other[place] = value;
            assert_eq!(Objection::read(&other), None, "{place} {value}");
        }
        let refused = |change: fn(&mut Objection), error| {
            let mut other = good.clone();
            change(&mut other);
            assert_eq!(other.opening(&RANDOM), Err(error));
        };
        refused(|o| o.reasons.clear(), Error::InvalidInput);
        refused(|o| o.reasons.reverse(), Error::InvalidInput);
        refused(|o| o.quotations.push(o.quotations[0]), Error::InvalidInput);
        refused(|o| o.signatures.push(KNOWN), Error::InvalidInput);
        refused(|o| o.quotations[0].part = 256, Error::Limit);
        refused(|o| o.quotations[0].start = 1 << 32, Error::Limit);
        refused(|o| o.quotations[0].length = 1 << 16, Error::Limit);
        refused(|o| o.signatures = vec![KNOWN; 5], Error::Limit);
    }

    /// The seal is the one every vote has. The reasons cannot be exchanged after the
    /// others have opened theirs, and the same vote without them does not open it.
    #[test]
    fn the_reasons_are_fixed_before_anybody_reveals() {
        let good = objection();
        let bytes = good.opening(&RANDOM).unwrap();
        assert!(bytes.len() >= MIN_SALT_LEN);
        let mut round = Round::new(5, b"evidence").unwrap();
        round.add_member("alice").unwrap();
        let seal = commitment(5, "alice", b"evidence", Verdict::Hold, &bytes).unwrap();
        round.commit("alice", seal).unwrap();
        round.open_reveals().unwrap();
        assert_eq!(round.phase(), Phase::Reveal);
        let mut other = good.clone();
        other.reasons = vec![ReportReason::Deception];
        for opening in [other.opening(&RANDOM).unwrap(), RANDOM.to_vec()] {
            assert_eq!(
                round.reveal("alice", Verdict::Hold, &opening),
                Err(Error::Binding)
            );
        }
        round.reveal("alice", Verdict::Hold, &bytes).unwrap();
    }

    #[test]
    fn the_host_makes_the_same_report_that_the_judge_would_have_written() {
        let action = FrozenAction::freeze(spec(0)).unwrap();
        let shown = inputs(&action);
        let contracts = contracts();
        let made = |member, vote| objection().report(&contracts, &shown, member, vote);
        let held = made("alice", Verdict::Hold).unwrap();
        assert_eq!(held, report(&shown));
        assert_eq!(rules().check(&contracts, &held, &shown), Ok(()));
        let denied = made("alice", Verdict::Deny).unwrap();
        assert_eq!(denied.proposed, Consequence::Deny);
        // Only an objection reports something, and bob is not a reporter here.
        for vote in [Verdict::Allow, Verdict::Abstain] {
            assert_eq!(made("alice", vote), None);
        }
        assert_eq!(made("carol", Verdict::Hold), None);
        let bob = made("bob", Verdict::Hold).unwrap();
        assert_eq!(
            rules().check(&contracts, &bob, &shown),
            Err(ReportFault::UnknownReporter)
        );
    }
}
