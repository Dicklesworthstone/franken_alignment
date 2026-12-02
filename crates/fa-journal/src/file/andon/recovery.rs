//! Record-bounded recovery of the original, exclusively locked Andon ledger.
use super::*;
use crate::replay::ReplayStatus;

/// Owns the writer lock and a private reconstruction. Drop to cancel.
/// Neither progress nor cancellation acknowledges a prefix.
#[must_use = "finish the complete recovery or drop it to release the lock"]
pub struct FileAndonRecovery {
    file: File,
    directory: File,
    extent: u64,
    encoded_len: u64,
    ledger: AndonLedger,
    head: Head,
    minimum: Head,
    // Exact independent bytes through minimum, released after that record matches.
    retained: Option<Vec<u8>>,
    status: ReplayStatus,
}

impl FileAndonLedger {
    /// Lock the existing file, bind the fixed header and capture its extent.
    /// No record is consumed until the first nonzero advance.
    pub fn begin_open(
        path: impl AsRef<Path>,
        identity: LedgerIdentity,
        minimum: Head,
    ) -> Result<FileAndonRecovery, Error> {
        let ledger = AndonLedger::new(identity).map_err(crate::Error::Model)?;
        if minimum.sequence > MAX_RECORDS {
            return Err(crate::Error::BehindAnchor.into());
        }
        let path = path.as_ref();
        let directory = parent_directory(path)?;
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        lock(&file)?;
        let metadata = file.metadata()?;
        let extent = metadata.len();
        if !metadata.is_file() || !(HEADER_BYTES..=MAX_FILE_BYTES).contains(&extent) {
            return Err(crate::Error::Limit.into());
        }
        let mut supplied_header = [0_u8; HEADER_BYTES as usize];
        file.read_exact(&mut supplied_header)?;
        let (expected_header, head) = header(identity);
        if supplied_header.as_slice() != expected_header.as_slice() {
            return Err(crate::Error::Binding.into());
        }
        if minimum.sequence == 0 && minimum != head {
            return Err(crate::Error::Binding.into());
        }

        let mut recovery = FileAndonRecovery {
            file,
            directory,
            extent,
            encoded_len: HEADER_BYTES,
            ledger,
            head,
            minimum,
            retained: None,
            status: ReplayStatus::Reading,
        };
        recovery.update_status()?;
        Ok(recovery)
    }

    /// Verify an independently retained copy of the original Andon file through
    /// exactly `minimum`. A later complete suffix is replayed by the same cursor.
    /// The caller supplies the original identity, head and archive separately.
    pub fn begin_open_anchored(
        path: impl AsRef<Path>,
        identity: LedgerIdentity,
        minimum: Head,
        archive: Vec<u8>,
    ) -> Result<FileAndonRecovery, Error> {
        let archive_len = archive.len() as u64;
        if !(HEADER_BYTES..=MAX_FILE_BYTES).contains(&archive_len) {
            return Err(crate::Error::Limit.into());
        }
        let (expected_header, _) = header(identity);
        if !archive.starts_with(&expected_header)
            || (minimum.sequence == 0) != (archive_len == HEADER_BYTES)
        {
            return Err(crate::Error::Binding.into());
        }
        let mut recovery = Self::begin_open(path, identity, minimum)?;
        if archive_len > recovery.extent {
            return Err(crate::Error::BehindAnchor.into());
        }
        if minimum.sequence != 0 {
            recovery.retained = Some(archive);
        }
        Ok(recovery)
    }
}

impl FileAndonRecovery {
    /// Progress of private replay. Ready still requires finish's durability barriers.
    pub fn status(&self) -> ReplayStatus {
        self.status
    }

    /// Process at most this many complete records. Each frame and the total
    /// extent retain their original byte ceilings. Filesystem I/O can block.
    pub fn advance(&mut self, max_records: u64) -> Result<ReplayStatus, Error> {
        if self.status == ReplayStatus::Failed {
            return Err(Error::Poisoned);
        }
        for _ in 0..max_records {
            if self.status == ReplayStatus::Ready {
                break;
            }
            // Latch before I/O and reduction. An error or unwind strands no usable prefix.
            self.status = ReplayStatus::Failed;
            self.read_record()?;
            self.update_status()?;
        }
        Ok(self.status)
    }

    fn update_status(&mut self) -> Result<(), Error> {
        self.status = if self.encoded_len == self.extent {
            if self.head.sequence < self.minimum.sequence {
                return Err(crate::Error::BehindAnchor.into());
            }
            ReplayStatus::Ready
        } else {
            ReplayStatus::Reading
        };
        Ok(())
    }

    fn read_record(&mut self) -> Result<(), Error> {
        if self.head.sequence >= MAX_RECORDS || self.extent - self.encoded_len < 8 {
            return Err(corrupt("Andon record count or truncated frame"));
        }
        let mut length = [0; 4];
        self.file.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length) as usize;
        if !(9..=MAX_FRAME_BYTES).contains(&length) {
            return Err(corrupt("Andon frame length"));
        }
        let next_len = self
            .encoded_len
            .checked_add(length as u64 + 8)
            .ok_or(crate::Error::Limit)?;
        if next_len > self.extent {
            return Err(corrupt("truncated Andon frame"));
        }
        let mut body = vec![0; length];
        self.file.read_exact(&mut body)?;
        let mut supplied_checksum = [0; 4];
        self.file.read_exact(&mut supplied_checksum)?;
        let sequence = u64::from_le_bytes(
            body[..8]
                .try_into()
                .map_err(|_| corrupt("Andon sequence"))?,
        );
        let checksum = checksum(self.head.checksum, &body);
        if sequence != self.head.sequence + 1 || checksum != u32::from_le_bytes(supplied_checksum) {
            return Err(corrupt("Andon sequence/checksum mismatch"));
        }
        if let Some(archive) = self.retained.as_deref() {
            // Both offsets lie within the fixed 128 MiB file ceiling.
            let retained = archive
                .get(self.encoded_len as usize..next_len as usize)
                .ok_or(crate::Error::Binding)?;
            let checksum_offset = 4 + length;
            if retained[..4] != (length as u32).to_le_bytes()
                || retained[4..checksum_offset] != body[..]
                || retained[checksum_offset..] != supplied_checksum
                || (sequence == self.minimum.sequence) != (next_len == archive.len() as u64)
            {
                return Err(crate::Error::Binding.into());
            }
        }
        let record = decode(&body[8..])?;
        if !apply(&mut self.ledger, &record)? {
            return Err(corrupt("duplicate Andon record"));
        }
        let next_head = Head { sequence, checksum };
        if sequence == self.minimum.sequence && next_head != self.minimum {
            return Err(crate::Error::Binding.into());
        }
        if sequence == self.minimum.sequence {
            self.retained = None;
        }
        self.head = next_head;
        self.encoded_len = next_len;

        Ok(())
    }

    /// Sync the complete recovered file and its parent under the same lock.
    /// Error, cancellation or premature finish releases the lock with no writer.
    pub fn finish(self) -> Result<FileAndonLedger, Error> {
        self.finish_with(|file, directory| {
            file.sync_all()?;
            directory.sync_all()
        })
    }

    pub(super) fn finish_with(
        self,
        synchronize: impl FnOnce(&File, &File) -> io::Result<()>,
    ) -> Result<FileAndonLedger, Error> {
        match self.status {
            ReplayStatus::Failed => return Err(Error::Poisoned),
            ReplayStatus::Reading => return Err(Error::RecoveryIncomplete),
            ReplayStatus::Ready => {}
        }
        let check_extent = || -> Result<(), Error> {
            if self.file.metadata()?.len() != self.extent {
                return Err(corrupt("Andon extent changed during recovery"));
            }
            Ok(())
        };
        check_extent()?;
        synchronize(&self.file, &self.directory)?;
        check_extent()?;
        Ok(FileAndonLedger {
            file: self.file,
            ledger: self.ledger,
            head: self.head,
            encoded_len: self.encoded_len,
            poisoned: false,
        })
    }
}
