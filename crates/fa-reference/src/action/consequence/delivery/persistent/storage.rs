//! Cooperating Unix owner lock and one canonical replacement. Only this module
//! performs I/O; journal replay always uses a memory-only publication endpoint.
use super::{JournalError, JournalFailure, JournalIo, MAX_JOURNAL_BYTES};
use std::cell::{Cell, RefCell};
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub(super) const CANONICAL: &str = "delivery.bin";
const PENDING: &str = "delivery.pending";
const LOCK: &str = "delivery.lock";

pub(super) struct Store {
    root: PathBuf,
    directory: File,
    owner: File,
    canonical: RefCell<Option<File>>,
    unacknowledged: Cell<bool>,
    #[cfg(test)]
    failure: Cell<Option<JournalIo>>,
    #[cfg(test)]
    steps: RefCell<Vec<JournalIo>>,
}
impl Drop for Store {
    fn drop(&mut self) {
        let _ = self.owner.unlock();
    }
}
fn failed(
    operation: JournalIo,
    error: io::Error,
    replacement_may_be_visible: bool,
) -> JournalError {
    JournalError::Io(JournalFailure {
        operation,
        kind: error.kind(),
        replacement_may_be_visible,
    })
}
fn io_result<T>(
    value: io::Result<T>,
    operation: JournalIo,
    visible: bool,
) -> Result<T, JournalError> {
    value.map_err(|error| failed(operation, error, visible))
}
fn regular(path: &Path, operation: JournalIo) -> Result<fs::Metadata, JournalError> {
    let metadata = io_result(fs::symlink_metadata(path), operation, false)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(JournalError::InvalidFile);
    }
    Ok(metadata)
}

pub(super) fn identity(path: &Path) -> Result<PathBuf, JournalError> {
    let meta = io_result(fs::symlink_metadata(path), JournalIo::Directory, false)?;
    if !meta.is_dir() || meta.file_type().is_symlink() || meta.permissions().mode() & 0o077 != 0 {
        return Err(JournalError::InvalidFile);
    }
    io_result(fs::canonicalize(path), JournalIo::Directory, false)
}
impl Store {
    /// Encode the complete first image against its intended canonical identity
    /// before claiming the directory. Creation remains exclusive. A changed
    /// parent during admission cannot publish an image bound to another path.
    pub(super) fn create_with_image(
        path: &Path,
        encode: impl FnOnce(&Path) -> Result<Vec<u8>, crate::Error>,
    ) -> Result<Self, JournalError> {
        let name = path.file_name().ok_or(JournalError::InvalidFile)?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let resolved_parent = io_result(fs::canonicalize(parent), JournalIo::Directory, false)?;
        let intended = resolved_parent.join(name);
        let image = encode(&intended)?;
        if io_result(fs::canonicalize(parent), JournalIo::Directory, false)? != resolved_parent {
            return Err(crate::Error::Binding.into());
        }
        // Exclusive creation uses the selected identity even if the caller's
        // parent alias is redirected between the recheck and directory creation.
        let store = Self::create(&intended)?;
        if store.identity() != intended {
            return Err(crate::Error::Binding.into());
        }
        store.replace(&image)?;
        Ok(store)
    }

    pub(super) fn create(path: &Path) -> Result<Self, JournalError> {
        io_result(
            DirBuilder::new().mode(0o700).create(path),
            JournalIo::Directory,
            false,
        )?;
        let root = identity(path)?;
        let directory = io_result(File::open(&root), JournalIo::Directory, false)?;
        let file = io_result(
            OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(root.join(LOCK)),
            JournalIo::Lock,
            false,
        )?;
        let store = Self::locked(root, directory, file, true)?;
        io_result(store.owner.sync_all(), JournalIo::FileSync, false)?;
        let parent = store.root.parent().ok_or(JournalError::InvalidFile)?;
        io_result(
            File::open(parent).and_then(|file| file.sync_all()),
            JournalIo::DirectorySync,
            false,
        )?;
        Ok(store)
    }
    pub(super) fn open(path: &Path) -> Result<Self, JournalError> {
        let root = identity(path)?;
        let directory = io_result(File::open(&root), JournalIo::Directory, false)?;
        let lock = root.join(LOCK);
        regular(&lock, JournalIo::Lock)?;
        let file = io_result(
            OpenOptions::new().read(true).write(true).open(lock),
            JournalIo::Lock,
            false,
        )?;
        let metadata = io_result(file.metadata(), JournalIo::Lock, false)?;
        if !metadata.is_file() {
            return Err(JournalError::InvalidFile);
        }
        Self::locked(root, directory, file, false)
    }
    fn locked(
        root: PathBuf,
        directory: File,
        file: File,
        creating: bool,
    ) -> Result<Self, JournalError> {
        match file.try_lock() {
            Ok(()) => {
                let canonical = if creating {
                    None
                } else {
                    let path = root.join(CANONICAL);
                    match regular(&path, JournalIo::Read) {
                        Ok(_) => Some(io_result(File::open(path), JournalIo::Read, false)?),
                        Err(JournalError::Io(failure))
                            if failure.kind == io::ErrorKind::NotFound =>
                        {
                            None
                        }
                        Err(error) => return Err(error),
                    }
                };
                let store = Self {
                    root,
                    directory,
                    owner: file,
                    canonical: RefCell::new(canonical),
                    unacknowledged: Cell::new(false),
                    #[cfg(test)]
                    failure: Cell::new(None),
                    #[cfg(test)]
                    steps: RefCell::default(),
                };
                store.check_custody(false)?;
                Ok(store)
            }
            Err(TryLockError::WouldBlock) => Err(JournalError::Busy),
            Err(TryLockError::Error(error)) => Err(failed(JournalIo::Lock, error, false)),
        }
    }
    pub(super) fn identity(&self) -> &Path {
        &self.root
    }
    // Retained descriptors prevent inode reuse. These boundary checks are for a
    // cooperating, operator-controlled filesystem, not hostile namespace races.
    fn check_custody(&self, visible: bool) -> Result<(), JournalError> {
        check_named(&self.root, &self.directory, JournalIo::Directory, visible)?;
        check_named(&self.root.join(LOCK), &self.owner, JournalIo::Lock, visible)?;
        let path = self.root.join(CANONICAL);
        if let Some(file) = self.canonical.borrow().as_ref() {
            check_named(&path, file, JournalIo::Read, visible)?;
        } else {
            match fs::symlink_metadata(&path) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(failed(JournalIo::Read, error, visible)),
                Ok(_) => return Err(changed(JournalIo::Read, visible)),
            }
        }
        Ok(())
    }

    pub(super) fn read(&self, limit: usize) -> Result<Vec<u8>, JournalError> {
        self.check_custody(false)?;
        let path = self.root.join(CANONICAL);
        let canonical = self.canonical.borrow();
        let retained = canonical.as_ref().ok_or(JournalError::InvalidFile)?;
        let file = io_result(File::open(&path), JournalIo::Read, false)?;
        let original = io_result(retained.metadata(), JournalIo::Read, false)?;
        let opened = io_result(file.metadata(), JournalIo::Read, false)?;
        if !same_file(&original, &opened) {
            return Err(changed(JournalIo::Read, false));
        }
        let bytes = read_opened(file, limit)?;
        self.check_custody(false)?;
        Ok(bytes)
    }

    /// A replacement was started and never fully acknowledged, by a failure or
    /// by an unwind. The file may then hold either image, until a reopening.
    pub(super) fn replacement_unacknowledged(&self) -> bool {
        self.unacknowledged.get()
    }

    pub(super) fn replace(&self, bytes: &[u8]) -> Result<(), JournalError> {
        self.unacknowledged.set(true);
        self.write_replacement(bytes)?;
        self.unacknowledged.set(false);
        Ok(())
    }

    fn write_replacement(&self, bytes: &[u8]) -> Result<(), JournalError> {
        self.check_custody(false)?;
        let pending = self.root.join(PENDING);
        // Leftover staged bytes block this owner; only verified exclusive reopen
        // may discard them. Neither an I/O error nor a staging file is an outcome.
        #[cfg(test)]
        self.at_barrier(JournalIo::Stage, false)?;
        let mut file = io_result(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&pending),
            JournalIo::Stage,
            false,
        )?;
        #[cfg(test)]
        self.at_barrier(JournalIo::Write, false)?;
        io_result(file.write_all(bytes), JournalIo::Write, false)?;
        #[cfg(test)]
        self.at_barrier(JournalIo::FileSync, false)?;
        io_result(file.sync_all(), JournalIo::FileSync, false)?;
        self.check_custody(false)?;
        check_named(&pending, &file, JournalIo::Stage, false)?;
        #[cfg(test)]
        self.at_barrier(JournalIo::Rename, true)?;
        io_result(
            fs::rename(&pending, self.root.join(CANONICAL)),
            JournalIo::Rename,
            true,
        )?;
        *self.canonical.borrow_mut() = Some(file);
        self.check_custody(true)?;
        #[cfg(test)]
        self.at_barrier(JournalIo::DirectorySync, true)?;
        io_result(self.directory.sync_all(), JournalIo::DirectorySync, true)?;
        self.check_custody(true)
    }

    #[cfg(test)]
    pub(super) fn fail_once(&self, stage: JournalIo) {
        self.failure.set(Some(stage));
    }

    #[cfg(test)]
    fn at_barrier(&self, stage: JournalIo, visible: bool) -> Result<(), JournalError> {
        if self.failure.get() == Some(stage) {
            self.failure.set(None);
            return Err(failed(stage, io::ErrorKind::Other.into(), visible));
        }
        self.steps.borrow_mut().push(stage);
        Ok(())
    }

    /// The steps of replacements and cleanups since the last call, in their order.
    #[cfg(test)]
    pub(super) fn take_steps(&self) -> Vec<JournalIo> {
        self.steps.take()
    }

    pub(super) fn confirm_and_cleanup(&self) -> Result<(), JournalError> {
        self.check_custody(false)?;
        let canonical = self.canonical.borrow();
        let file = canonical.as_ref().ok_or(JournalError::InvalidFile)?;
        #[cfg(test)]
        self.steps.borrow_mut().push(JournalIo::FileSync);
        io_result(file.sync_all(), JournalIo::FileSync, false)?;
        #[cfg(test)]
        self.steps.borrow_mut().push(JournalIo::DirectorySync);
        io_result(self.directory.sync_all(), JournalIo::DirectorySync, false)?;
        self.check_custody(false)?;
        let pending = self.root.join(PENDING);
        match fs::symlink_metadata(&pending) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.file_type().is_symlink() {
                    return Err(JournalError::InvalidFile);
                }
                #[cfg(test)]
                self.steps.borrow_mut().push(JournalIo::Cleanup);
                io_result(fs::remove_file(pending), JournalIo::Cleanup, false)?;
                #[cfg(test)]
                self.steps.borrow_mut().push(JournalIo::DirectorySync);
                io_result(self.directory.sync_all(), JournalIo::DirectorySync, false)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(failed(JournalIo::Cleanup, error, false)),
        }
        self.check_custody(false)
    }
}

fn same_file(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    left.dev() == right.dev() && left.ino() == right.ino()
}

fn changed(operation: JournalIo, visible: bool) -> JournalError {
    failed(operation, io::ErrorKind::InvalidData.into(), visible)
}

fn check_named(
    path: &Path,
    file: &File,
    operation: JournalIo,
    visible: bool,
) -> Result<(), JournalError> {
    let named = io_result(fs::symlink_metadata(path), operation, visible)?;
    let held = io_result(file.metadata(), operation, visible)?;
    if !same_file(&named, &held) || named.file_type().is_symlink() {
        return Err(changed(operation, visible));
    }
    Ok(())
}

pub(super) fn read(path: &Path, limit: usize) -> Result<Vec<u8>, JournalError> {
    if limit == 0 || limit > MAX_JOURNAL_BYTES {
        return Err(crate::Error::Limit.into());
    }
    let before = regular(path, JournalIo::Read)?;
    if before.len() > limit as u64 {
        return Err(crate::Error::Limit.into());
    }
    let file = io_result(File::open(path), JournalIo::Read, false)?;
    read_opened(file, limit)
}

fn read_opened(file: File, limit: usize) -> Result<Vec<u8>, JournalError> {
    if limit == 0 || limit > MAX_JOURNAL_BYTES {
        return Err(crate::Error::Limit.into());
    }
    let opened = io_result(file.metadata(), JournalIo::Read, false)?;
    if !opened.is_file() {
        return Err(JournalError::InvalidFile);
    }
    if opened.len() > limit as u64 {
        return Err(crate::Error::Limit.into());
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(usize::try_from(opened.len()).map_err(|_| crate::Error::Limit)?)
        .map_err(|_| crate::Error::Limit)?;
    io_result(
        file.take(limit as u64 + 1).read_to_end(&mut bytes),
        JournalIo::Read,
        false,
    )?;
    if bytes.len() > limit {
        return Err(crate::Error::Limit.into());
    }
    Ok(bytes)
}
