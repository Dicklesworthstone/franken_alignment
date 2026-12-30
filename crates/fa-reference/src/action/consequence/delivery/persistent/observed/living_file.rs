//! Read a file that a living program replaces again and again.
//!
//! A reading counts only if the path named one and the same unchanged regular file from
//! the first look to the last. A producer that has to give signs of life replaces its
//! file so often that this fails by chance. That is no reason to withdraw anything, so
//! such a reading is thrown away and taken anew.
//!
//! The folder belongs to the operator. Equal metadata prove nothing against somebody who
//! may write there.

use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::SystemTime;

const ATTEMPTS: usize = 16;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Reading {
    pub bytes: Vec<u8>,
    /// When the file was last written or touched.
    pub written: SystemTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReadingError {
    Io(io::ErrorKind),
    /// A link, a folder or anything else that is no regular file.
    NotAFile,
    TooLong,
    /// It changed during every attempt, or there was no allowance left for another.
    NeverStill,
}

impl From<io::Error> for ReadingError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// Returns nothing that is longer than `maximum` bytes, and no mixture of two versions.
pub(super) fn read(path: &Path, maximum: usize) -> Result<Reading, ReadingError> {
    read_with(path, maximum, enough(maximum), |_| {})
}

/// The same for a caller who has set aside bytes for one reading only: all attempts
/// together read at most `maximum` and the one byte that shows a file is too long.
pub(super) fn read_once_paid(path: &Path, maximum: usize) -> Result<Reading, ReadingError> {
    read_with(path, maximum, maximum as u64 + 1, |_| {})
}

/// Room for every attempt, also for a file that is always as long as its limit.
fn enough(maximum: usize) -> u64 {
    ATTEMPTS as u64 * (maximum as u64 + 1)
}

/// `meanwhile` is called with the number of the attempt after its bytes were read and
/// before the last look. Outside the tests nothing happens there.
fn read_with(
    path: &Path,
    maximum: usize,
    mut allowance: u64,
    mut meanwhile: impl FnMut(usize),
) -> Result<Reading, ReadingError> {
    for attempt in 0..ATTEMPTS {
        let named = regular(path, maximum)?;
        if named.len() >= allowance {
            break;
        }
        let mut file = File::open(path)?;
        if stamp(&named) != stamp(&file.metadata()?) {
            continue;
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(named.len() as usize + 1)
            .map_err(|_| ReadingError::TooLong)?;
        (&mut file)
            .take(allowance.min(maximum as u64 + 1))
            .read_to_end(&mut bytes)?;
        if bytes.len() > maximum {
            return Err(ReadingError::TooLong);
        }
        allowance -= bytes.len() as u64;
        meanwhile(attempt);
        let last = file.metadata()?;
        if stamp(&named) == stamp(&last) && stamp(&named) == stamp(&regular(path, maximum)?) {
            return Ok(Reading {
                bytes,
                written: last.modified()?,
            });
        }
    }
    Err(ReadingError::NeverStill)
}

fn regular(path: &Path, maximum: usize) -> Result<Metadata, ReadingError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() {
        return Err(ReadingError::NotAFile);
    }
    if metadata.len() > maximum as u64 {
        return Err(ReadingError::TooLong);
    }
    Ok(metadata)
}

fn stamp(metadata: &Metadata) -> (u64, u64, u64, i64, i64, i64, i64) {
    (
        metadata.dev(),
        metadata.ino(),
        metadata.len(),
        metadata.mtime(),
        metadata.mtime_nsec(),
        metadata.ctime(),
        metadata.ctime_nsec(),
    )
}

#[cfg(test)]
mod tests;
