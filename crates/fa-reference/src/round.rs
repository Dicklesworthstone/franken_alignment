//! Frozen commit--reveal reference semantics (plan §9.2, FI-A14).
//!
//! A member seals its vote before any vote is opened. The seal is SHA-256 over
//! the round, the member, the evidence root, the verdict and a salt, each with
//! its length in front. Opening it takes the same verdict and the same salt.
//!
//! Until 2026-12-28 the seal was a 64-bit FNV-1a checksum. A member could seal
//! "hold" and construct a salt that opened the same seal as "allow". A test
//! below keeps two such salts and shows that they do not open this seal.
//!
//! # What the seal does not show
//!
//! It fixes a vote. It does not say who sealed it, whether the member is honest
//! or independent, or whether its salt is secret. Whoever knows the salt knows
//! the vote, and a short salt could be guessed, so one below [`MIN_SALT_LEN`]
//! is refused. That the bytes are random is up to whoever supplies them.

pub mod review;

use crate::Error;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;

/// Stands in front of every sealed vote, so that no other use of SHA-256 can
/// produce the same input. Version 1 was the checksum.
pub const COMMITMENT_DOMAIN: &[u8] = b"fa-reference/congress/round/commitment/v2";
pub const MAX_MEMBERS: usize = 256;
pub const MAX_FIELD_LEN: usize = 4096;
/// There are only four verdicts, so the salt is all that keeps a seal closed.
pub const MIN_SALT_LEN: usize = 16;

/// A sealed vote.
pub type Digest = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Allow,
    Hold,
    Deny,
    Abstain,
}

impl Verdict {
    const fn canonical_tag(self) -> u8 {
        match self {
            Self::Allow => 1,
            Self::Hold => 2,
            Self::Deny => 3,
            Self::Abstain => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Commit,
    Reveal,
}

/// A committed member without a valid reveal is missing, not abstaining.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberOutcome {
    Missing,
    Revealed(Verdict),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MemberSlot {
    commitment: Option<Digest>,
    outcome: MemberOutcome,
}

/// One fixed-membership transcript. Membership freezes when the first
/// commitment arrives, before any commitment may influence later membership.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    id: u64,
    evidence_root: Vec<u8>,
    phase: Phase,
    membership_frozen: bool,
    members: BTreeMap<String, MemberSlot>,
}

impl Round {
    pub fn new(id: u64, evidence_root: &[u8]) -> Result<Self, Error> {
        validate_nonempty_field(evidence_root)?;
        Ok(Self {
            id,
            evidence_root: evidence_root.to_vec(),
            phase: Phase::Commit,
            membership_frozen: false,
            members: BTreeMap::new(),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn evidence_root(&self) -> &[u8] {
        &self.evidence_root
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn add_member(&mut self, member: &str) -> Result<(), Error> {
        if self.phase != Phase::Commit || self.membership_frozen {
            return Err(Error::WrongState);
        }
        validate_nonempty_field(member.as_bytes())?;
        if self.members.contains_key(member) {
            return Err(Error::Duplicate);
        }
        if self.members.len() >= MAX_MEMBERS {
            return Err(Error::Limit);
        }
        self.members.insert(
            member.to_owned(),
            MemberSlot {
                commitment: None,
                outcome: MemberOutcome::Missing,
            },
        );
        Ok(())
    }

    pub fn commit(&mut self, member: &str, digest: Digest) -> Result<(), Error> {
        if self.phase != Phase::Commit {
            return Err(Error::WrongState);
        }
        let slot = self.members.get_mut(member).ok_or(Error::Missing)?;
        if slot.commitment.is_some() {
            return Err(Error::Duplicate);
        }
        self.membership_frozen = true;
        slot.commitment = Some(digest);
        Ok(())
    }

    /// Close the independent phase. No evidence, identity, or membership
    /// mutation API exists after this transition.
    pub fn open_reveals(&mut self) -> Result<(), Error> {
        if self.phase != Phase::Commit {
            return Err(Error::WrongState);
        }
        if self.members.is_empty() {
            return Err(Error::Missing);
        }
        self.membership_frozen = true;
        self.phase = Phase::Reveal;
        Ok(())
    }

    /// Verify and record exactly one reveal. A rejected or second reveal leaves
    /// a first valid result intact.
    pub fn reveal(&mut self, member: &str, verdict: Verdict, salt: &[u8]) -> Result<(), Error> {
        if self.phase != Phase::Reveal {
            return Err(Error::WrongState);
        }
        let expected = self
            .members
            .get(member)
            .ok_or(Error::Missing)?
            .commitment
            .ok_or(Error::Missing)?;
        let actual = commitment(self.id, member, &self.evidence_root, verdict, salt)?;
        if actual != expected {
            return Err(Error::Binding);
        }
        let slot = self.members.get_mut(member).ok_or(Error::Missing)?;
        if slot.outcome != MemberOutcome::Missing {
            return Err(Error::Duplicate);
        }
        slot.outcome = MemberOutcome::Revealed(verdict);
        Ok(())
    }

    pub fn outcome(&self, member: &str) -> Result<MemberOutcome, Error> {
        self.members
            .get(member)
            .map(|slot| slot.outcome)
            .ok_or(Error::Missing)
    }

    /// Includes every frozen member, including members still marked `Missing`.
    pub fn outcomes(&self) -> BTreeMap<&str, MemberOutcome> {
        self.members
            .iter()
            .map(|(member, slot)| (member.as_str(), slot.outcome))
            .collect()
    }
}

/// Seal a vote. Each field has its length in front, so two different votes
/// never give the same input. A salt below [`MIN_SALT_LEN`] is `InvalidInput`.
pub fn commitment(
    round_id: u64,
    member: &str,
    evidence_root: &[u8],
    verdict: Verdict,
    salt: &[u8],
) -> Result<Digest, Error> {
    validate_nonempty_field(member.as_bytes())?;
    validate_nonempty_field(evidence_root)?;
    validate_field_len(salt)?;
    if salt.len() < MIN_SALT_LEN {
        return Err(Error::InvalidInput);
    }

    let mut preimage = Vec::with_capacity(
        (COMMITMENT_DOMAIN.len() + member.len() + evidence_root.len() + salt.len()) + (6 * 8) + 9,
    );
    frame(&mut preimage, COMMITMENT_DOMAIN);
    frame(&mut preimage, &round_id.to_be_bytes());
    frame(&mut preimage, member.as_bytes());
    frame(&mut preimage, evidence_root);
    frame(&mut preimage, &[verdict.canonical_tag()]);
    frame(&mut preimage, salt);
    Ok(sha256(&preimage))
}

fn validate_nonempty_field(field: &[u8]) -> Result<(), Error> {
    if field.is_empty() {
        return Err(Error::InvalidInput);
    }
    validate_field_len(field)
}

fn validate_field_len(field: &[u8]) -> Result<(), Error> {
    if field.len() > MAX_FIELD_LEN {
        return Err(Error::Limit);
    }
    Ok(())
}

fn frame(preimage: &mut Vec<u8>, field: &[u8]) {
    preimage.extend_from_slice(&(field.len() as u64).to_be_bytes());
    preimage.extend_from_slice(field);
}

pub(crate) fn sha256(bytes: &[u8]) -> Digest {
    Sha256::digest(bytes).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round() -> Round {
        let mut round = Round::new(7, b"evidence-root-a").unwrap();
        round.add_member("alice").unwrap();
        round.add_member("bob").unwrap();
        round
    }

    fn alice_commitment(round: &Round, verdict: Verdict, salt: &[u8]) -> Digest {
        commitment(round.id(), "alice", round.evidence_root(), verdict, salt).unwrap()
    }

    #[test]
    fn commitment_binds_verdict() {
        let digest = commitment(
            7,
            "alice",
            b"evidence-root-a",
            Verdict::Allow,
            b"salt-a, 16 bytes",
        )
        .unwrap();
        assert_ne!(
            digest,
            commitment(
                8,
                "alice",
                b"evidence-root-a",
                Verdict::Allow,
                b"salt-a, 16 bytes"
            )
            .unwrap()
        );
        assert_ne!(
            digest,
            commitment(
                7,
                "bob",
                b"evidence-root-a",
                Verdict::Allow,
                b"salt-a, 16 bytes"
            )
            .unwrap()
        );
        assert_ne!(
            digest,
            commitment(
                7,
                "alice",
                b"evidence-root-b",
                Verdict::Allow,
                b"salt-a, 16 bytes"
            )
            .unwrap()
        );
        assert_ne!(
            digest,
            commitment(
                7,
                "alice",
                b"evidence-root-a",
                Verdict::Deny,
                b"salt-a, 16 bytes"
            )
            .unwrap()
        );
        assert_ne!(
            digest,
            commitment(
                7,
                "alice",
                b"evidence-root-a",
                Verdict::Allow,
                b"salt-b, 16 bytes"
            )
            .unwrap()
        );
    }

    #[test]
    fn valid_reveals_are_recorded_for_the_frozen_members() {
        let mut round = round();
        let alice = alice_commitment(&round, Verdict::Allow, b"salt-a, 16 bytes");
        let bob = commitment(
            round.id(),
            "bob",
            round.evidence_root(),
            Verdict::Hold,
            b"salt-b, 16 bytes",
        )
        .unwrap();
        round.commit("alice", alice).unwrap();
        round.commit("bob", bob).unwrap();
        round.open_reveals().unwrap();
        round
            .reveal("alice", Verdict::Allow, b"salt-a, 16 bytes")
            .unwrap();
        round
            .reveal("bob", Verdict::Hold, b"salt-b, 16 bytes")
            .unwrap();
        assert_eq!(
            round.outcome("alice"),
            Ok(MemberOutcome::Revealed(Verdict::Allow))
        );
        assert_eq!(
            round.outcome("bob"),
            Ok(MemberOutcome::Revealed(Verdict::Hold))
        );
    }

    #[test]
    fn conflicting_reveal_rejected() {
        let mut round = round();
        let digest = alice_commitment(&round, Verdict::Allow, b"salt-a, 16 bytes");
        round.commit("alice", digest).unwrap();
        round.open_reveals().unwrap();
        round
            .reveal("alice", Verdict::Allow, b"salt-a, 16 bytes")
            .unwrap();
        let before = round.outcome("alice");
        assert_eq!(
            round.reveal("alice", Verdict::Deny, b"other salt, 16 bytes"),
            Err(Error::Binding)
        );
        assert_eq!(round.outcome("alice"), before);
    }

    #[test]
    fn missing_reveal_is_missing_not_abstain() {
        let mut round = round();
        let alice = alice_commitment(&round, Verdict::Abstain, b"salt-a, 16 bytes");
        let bob = commitment(
            round.id(),
            "bob",
            round.evidence_root(),
            Verdict::Hold,
            b"salt-b, 16 bytes",
        )
        .unwrap();
        round.commit("alice", alice).unwrap();
        round.commit("bob", bob).unwrap();
        round.open_reveals().unwrap();
        round
            .reveal("alice", Verdict::Abstain, b"salt-a, 16 bytes")
            .unwrap();
        assert_eq!(
            round.outcome("alice"),
            Ok(MemberOutcome::Revealed(Verdict::Abstain))
        );
        assert_eq!(round.outcome("bob"), Ok(MemberOutcome::Missing));
        assert_eq!(round.outcomes().len(), 2);
        assert_eq!(round.outcomes().get("bob"), Some(&MemberOutcome::Missing));
    }

    #[test]
    fn membership_frozen_after_open() {
        let mut round = round();
        let digest = alice_commitment(&round, Verdict::Allow, b"salt-a, 16 bytes");
        round.commit("alice", digest).unwrap();
        assert_eq!(round.add_member("mallory"), Err(Error::WrongState));
        assert_eq!(round.member_count(), 2);
        round.open_reveals().unwrap();
        assert_eq!(round.add_member("carol"), Err(Error::WrongState));
        assert_eq!(round.commit("bob", [1; 32]), Err(Error::WrongState));
    }

    #[test]
    fn invalid_reveal_and_duplicate_commit_do_not_mutate_member_slot() {
        let mut round = round();
        let digest = alice_commitment(&round, Verdict::Allow, b"salt-a, 16 bytes");
        round.commit("alice", digest).unwrap();
        assert_eq!(round.commit("alice", digest), Err(Error::Duplicate));
        round.open_reveals().unwrap();
        assert_eq!(
            round.reveal("alice", Verdict::Allow, b"wrong salt, 16 bytes"),
            Err(Error::Binding)
        );
        assert_eq!(round.outcome("alice"), Ok(MemberOutcome::Missing));
        round
            .reveal("alice", Verdict::Allow, b"salt-a, 16 bytes")
            .unwrap();
        let before_duplicate = round.clone();
        assert_eq!(
            round.reveal("alice", Verdict::Allow, b"salt-a, 16 bytes"),
            Err(Error::Duplicate)
        );
        assert_eq!(round, before_duplicate);
    }

    #[test]
    fn commit_after_reveals_open_is_rejected() {
        let mut round = round();
        round.open_reveals().unwrap();
        assert_eq!(round.commit("alice", [1; 32]), Err(Error::WrongState));
        assert_eq!(
            round.reveal("alice", Verdict::Allow, b"salt-a, 16 bytes"),
            Err(Error::Missing)
        );
    }

    /// NIST, FIPS 180-4 examples: nothing, one block, two blocks, a million letters. The last
    /// one goes through the code that hashes many blocks at once.
    #[test]
    fn the_function_that_seals_gives_the_published_sha256_values() {
        let hex = |digest: Digest| digest.map(|byte| format!("{byte:02x}")).concat();
        for (input, expected) in [
            (
                Vec::new(),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                b"abc".to_vec(),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".to_vec(),
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                vec![b'a'; 1_000_000],
                "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
            ),
        ] {
            assert_eq!(hex(sha256(&input)), expected);
        }
        // One complete vote. Python's hashlib computed this value from the same fields.
        assert_eq!(
            hex(commitment(
                7,
                "judge",
                b"evidence-root-a",
                Verdict::Allow,
                b"a salt for tests"
            )
            .unwrap()),
            "9c4f0f0a245c306791514c84b51eb553e8fac963c31ef0671f5071e602d70d91"
        );
    }

    /// The seal of version 1. It exists only here, to show that the two salts below are a real
    /// attack on it.
    fn old_seal(verdict: Verdict, salt: &[u8]) -> u64 {
        let mut framed = Vec::new();
        frame(&mut framed, b"fa-reference/congress/round/commitment/v1");
        frame(&mut framed, &7_u64.to_be_bytes());
        frame(&mut framed, b"judge");
        frame(&mut framed, b"evidence-root-a");
        frame(&mut framed, &[verdict.canonical_tag()]);
        frame(&mut framed, salt);
        framed
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |digest, &byte| {
                (digest ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            })
    }

    #[test]
    fn a_vote_cannot_be_opened_as_another_with_a_salt_made_for_it() {
        let hold = b"a salt that the judge chose firs";
        // Constructed with lattice reduction in under a second.
        let allow: [u8; 32] = [
            0x44, 0x20, 0x82, 0x3c, 0xfd, 0xe6, 0xf1, 0xc2, 0x6b, 0x30, 0xf9, 0x0e, 0xc7, 0xdd,
            0x01, 0xe4, 0x04, 0x1f, 0x0e, 0x7b, 0x1e, 0x04, 0x3b, 0x0b, 0x03, 0x00, 0x03, 0x04,
            0x02, 0x02, 0x01, 0x03,
        ];
        assert_eq!(
            old_seal(Verdict::Hold, hold),
            old_seal(Verdict::Allow, &allow)
        );

        let mut round = Round::new(7, b"evidence-root-a").unwrap();
        round.add_member("judge").unwrap();
        let sealed = commitment(7, "judge", round.evidence_root(), Verdict::Hold, hold).unwrap();
        round.commit("judge", sealed).unwrap();
        round.open_reveals().unwrap();
        assert_eq!(
            round.reveal("judge", Verdict::Allow, &allow),
            Err(Error::Binding)
        );
        assert_eq!(round.outcome("judge"), Ok(MemberOutcome::Missing));
        round.reveal("judge", Verdict::Hold, hold).unwrap();
    }

    #[test]
    fn every_single_changed_bit_of_a_seal_refuses_the_true_vote() {
        let salt = b"a salt for tests";
        let sealed = alice_commitment(&round(), Verdict::Allow, salt);
        for bit in 0..256 {
            let mut changed = sealed;
            changed[bit / 8] ^= 1 << (bit % 8);
            let mut round = round();
            round.commit("alice", changed).unwrap();
            round.open_reveals().unwrap();
            assert_eq!(
                round.reveal("alice", Verdict::Allow, salt),
                Err(Error::Binding)
            );
        }
    }

    #[test]
    fn a_salt_that_could_be_guessed_neither_seals_nor_opens() {
        let salt = [7; MIN_SALT_LEN];
        for short in 0..MIN_SALT_LEN {
            assert_eq!(
                commitment(7, "alice", b"root", Verdict::Allow, &salt[..short]),
                Err(Error::InvalidInput)
            );
        }
        assert!(commitment(7, "alice", b"root", Verdict::Allow, &salt).is_ok());

        // A member that computed the seal itself, with a short salt, gets no vote.
        let mut framed = Vec::new();
        frame(&mut framed, COMMITMENT_DOMAIN);
        frame(&mut framed, &7_u64.to_be_bytes());
        frame(&mut framed, b"alice");
        frame(&mut framed, b"evidence-root-a");
        frame(&mut framed, &[Verdict::Allow.canonical_tag()]);
        frame(&mut framed, b"short");
        let mut round = round();
        round.commit("alice", sha256(&framed)).unwrap();
        round.open_reveals().unwrap();
        assert_eq!(
            round.reveal("alice", Verdict::Allow, b"short"),
            Err(Error::InvalidInput)
        );
        assert_eq!(round.outcome("alice"), Ok(MemberOutcome::Missing));
    }

    #[test]
    fn the_domain_separator_is_part_of_the_preimage() {
        let mut framed = Vec::new();
        frame(&mut framed, COMMITMENT_DOMAIN);
        frame(&mut framed, &1_u64.to_be_bytes());
        frame(&mut framed, b"alice");
        frame(&mut framed, b"evidence-root-a");
        frame(&mut framed, &[Verdict::Allow.canonical_tag()]);
        frame(&mut framed, b"salt-a, 16 bytes");

        // Positive: the commitment is exactly this preimage, domain tag first,
        // every field length-framed in this order. Reordering a field, dropping
        // a length prefix or moving the tag fails here.
        assert_eq!(
            commitment(
                1,
                "alice",
                b"evidence-root-a",
                Verdict::Allow,
                b"salt-a, 16 bytes"
            )
            .unwrap(),
            sha256(&framed)
        );

        // Causal negative: the same fields without the domain tag hash to a
        // different value, so a commitment minted for this context cannot be
        // reused by another that frames its own tag. Every other assertion in
        // this module compares two commitments, and the tag is a shared
        // constant prefix, so deleting it from the preimage would leave all of
        // them green. This is the only assertion that catches it.
        let mut unseparated = Vec::new();
        frame(&mut unseparated, &1_u64.to_be_bytes());
        frame(&mut unseparated, b"alice");
        frame(&mut unseparated, b"evidence-root-a");
        frame(&mut unseparated, &[Verdict::Allow.canonical_tag()]);
        frame(&mut unseparated, b"salt-a, 16 bytes");
        assert_ne!(sha256(&framed), sha256(&unseparated));
    }

    #[test]
    fn maximum_member_and_field_bounds_are_exact_and_reject_without_mutation() {
        let exact_root = vec![b'r'; MAX_FIELD_LEN];
        assert!(Round::new(1, &exact_root).is_ok());
        assert_eq!(
            Round::new(1, &vec![b'r'; MAX_FIELD_LEN + 1]),
            Err(Error::Limit)
        );

        let mut round = Round::new(2, b"root").unwrap();
        for number in 0..MAX_MEMBERS {
            round.add_member(&format!("member-{number}")).unwrap();
        }
        assert_eq!(round.member_count(), MAX_MEMBERS);
        let before_extra_member = round.clone();
        assert_eq!(round.add_member("one-too-many"), Err(Error::Limit));
        assert_eq!(round, before_extra_member);

        let exact_salt = vec![b's'; MAX_FIELD_LEN];
        assert!(commitment(2, "member-0", b"root", Verdict::Allow, &exact_salt).is_ok());
        assert_eq!(
            commitment(
                2,
                "member-0",
                b"root",
                Verdict::Allow,
                &vec![b's'; MAX_FIELD_LEN + 1]
            ),
            Err(Error::Limit)
        );
    }
}
