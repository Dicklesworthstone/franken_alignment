//! Values that judgments rest on, kept once and outside the judgments (FA-060, plan 7.7).
//!
//! A judgment copies every value it rests on, so many judgments on the same data cost many
//! times the data. `WitnessJudgment::spill` moves the values here. What stays behind says
//! which keys there were, in which version, how long each value was and which chunk holds
//! it, so most changes are seen without any chunk.
//!
//! A chunk is one value. It never changes, and its identity is the SHA-256 of its bytes: a
//! chunk that comes back damaged is refused. A judgment whose chunk is missing cannot be
//! confirmed; it is refused, never taken for valid. Nothing here does any file work. Who
//! wants the chunks on a disk writes what `iter` gives and hands it back to `load`.
use super::{Kept, MAX_VALUE_BYTES, Witness, WitnessJudgment};
use crate::{Error, round::sha256};
use std::collections::BTreeMap;

pub const MAX_CHUNKS: usize = 4096;
pub const MAX_CHUNK_BYTES: usize = MAX_CHUNKS * MAX_VALUE_BYTES;

/// The SHA-256 of one kept value. Two different values with one identity would be a
/// collision, which is assumed not to happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChunkId([u8; 32]);

impl ChunkId {
    pub const BYTES: usize = 32;

    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn bytes(self) -> [u8; 32] {
        self.0
    }
}

/// A bounded set of values. It only grows. What no longer fits stays in the judgment.
#[derive(Debug)]
pub struct WitnessChunks {
    limit: usize,
    bytes: usize,
    hashed_bytes: u64,
    chunks: BTreeMap<ChunkId, Box<[u8]>>,
}

impl WitnessChunks {
    /// `limit` is in value bytes. Beside them each chunk costs its identity and the map.
    pub fn new(limit: usize) -> Result<Self, Error> {
        if limit == 0 || limit > MAX_CHUNK_BYTES {
            return Err(Error::Limit);
        }
        Ok(Self {
            limit,
            bytes: 0,
            hashed_bytes: 0,
            chunks: BTreeMap::new(),
        })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Value bytes kept here, each value once.
    #[must_use]
    pub const fn kept_bytes(&self) -> usize {
        self.bytes
    }

    /// Bytes hashed so far, to keep a value and to check one that came back. A refused
    /// chunk and a value that was here already are counted as well.
    #[must_use]
    pub const fn hashed_bytes(&self) -> u64 {
        self.hashed_bytes
    }

    #[must_use]
    pub fn get(&self, id: ChunkId) -> Option<&[u8]> {
        self.chunks.get(&id).map(|chunk| &**chunk)
    }

    pub fn iter(&self) -> impl Iterator<Item = (ChunkId, &[u8])> {
        self.chunks.iter().map(|(id, chunk)| (*id, &**chunk))
    }

    /// Take back a chunk that was kept elsewhere. Other bytes than the ones it was made
    /// from are refused, and nothing changes.
    pub fn load(&mut self, id: ChunkId, value: &[u8]) -> Result<(), Error> {
        if value.is_empty() || value.len() > MAX_VALUE_BYTES {
            return Err(Error::Limit);
        }
        if self.identify(value)? != id {
            return Err(Error::Binding);
        }
        self.insert(id, value)
    }

    fn keep(&mut self, value: &[u8]) -> Result<ChunkId, Error> {
        let id = self.identify(value)?;
        self.insert(id, value)?;
        Ok(id)
    }

    fn identify(&mut self, value: &[u8]) -> Result<ChunkId, Error> {
        self.hashed_bytes = self
            .hashed_bytes
            .checked_add(value.len() as u64)
            .ok_or(Error::Overflow)?;
        Ok(ChunkId(sha256(value)))
    }

    fn insert(&mut self, id: ChunkId, value: &[u8]) -> Result<(), Error> {
        if self.chunks.contains_key(&id) {
            return Ok(());
        }
        let bytes = self.bytes + value.len();
        if bytes > self.limit || self.chunks.len() == MAX_CHUNKS {
            return Err(Error::Limit);
        }
        self.chunks.insert(id, value.into());
        self.bytes = bytes;
        Ok(())
    }
}

impl WitnessJudgment {
    /// Move the values this judgment rests on into `chunks`. A value no longer than an
    /// identity stays. `Limit` means that the store is full: what is left over stays too,
    /// and the judgment can be checked as before, with the chunks it already uses.
    pub fn spill(&mut self, chunks: &mut WitnessChunks) -> Result<(), Error> {
        for value in self.witnesses.iter_mut().flat_map(Witness::values_mut) {
            if let Kept::Here(bytes) = value
                && bytes.len() > ChunkId::BYTES
            {
                *value = Kept::Outside {
                    chunk: chunks.keep(bytes)?,
                    bytes: bytes.len(),
                };
            }
        }
        Ok(())
    }

    /// The chunks without which this judgment cannot be confirmed.
    pub fn outside(&self) -> impl Iterator<Item = ChunkId> {
        self.witnesses
            .iter()
            .flat_map(Witness::values)
            .filter_map(|value| match value {
                Kept::Here(_) => None,
                Kept::Outside { chunk, .. } => Some(*chunk),
            })
    }

    /// Value bytes in the judgment itself, and an identity for each value outside it.
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        self.witnesses
            .iter()
            .flat_map(Witness::values)
            .map(|value| match value {
                Kept::Here(bytes) => bytes.len(),
                Kept::Outside { .. } => ChunkId::BYTES,
            })
            .sum()
    }
}

#[cfg(test)]
mod tests;
