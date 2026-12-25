//! Canonical path and inode checks for independently retained native history inputs.
use super::{debug, operator};
use fa_reference::action::consequence::delivery::persistent::{
    JournalError,
    observed::stream::generated::checked::source::{
        FileGeneratedSourceRecoveryProgress, FileGeneratedSourceRecoveryStatus,
    },
};
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

/// Paths are operator-controlled for the duration of this read. Check existing
/// inode identities as well as canonical paths, including paths that do not yet
/// exist. A hard link or a symlink cannot turn a selected live input into an
/// independent recipe, candidate or archive.
pub(super) struct ProtectedInput {
    path: PathBuf,
    inode: Option<(u64, u64)>,
}

impl ProtectedInput {
    pub(super) fn resolve(path: &Path) -> Result<Self, String> {
        let path = operator::resolve(path)?;
        let inode = match fs::metadata(&path) {
            Ok(metadata) => Some((metadata.dev(), metadata.ino())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(debug(error)),
        };
        Ok(Self { path, inode })
    }

    pub(super) fn check(inputs: &[Self], path: &Path) -> Result<(), String> {
        let candidate = Self::resolve(path)?;
        if inputs.iter().any(|input| {
            input.path.starts_with(&candidate.path)
                || candidate.path.starts_with(&input.path)
                || (input.inode.is_some() && input.inode == candidate.inode)
        }) {
            return Err("native replay input aliases the authority store, history anchor, or a live evidence source".into());
        }
        Ok(())
    }
}

/// Advance the sealed original native cursor one event at a time, honoring the
/// caller's checkpoint through Ready before consuming it in the selected finalizer.
pub(super) fn finish_replay<R, T>(
    mut run: R,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
    progress: impl Fn(&R) -> FileGeneratedSourceRecoveryProgress,
    advance: impl Fn(&mut R, usize, usize) -> Result<FileGeneratedSourceRecoveryProgress, JournalError>,
    finish: impl FnOnce(R) -> Result<T, JournalError>,
) -> Result<T, String> {
    loop {
        checkpoint()?;
        let current = progress(&run);
        match current.status {
            FileGeneratedSourceRecoveryStatus::Ready => return finish(run).map_err(debug),
            FileGeneratedSourceRecoveryStatus::Replaying => {
                advance(&mut run, current.replayed_events, 1).map_err(debug)?;
            }
            status => return Err(format!("native historical replay interrupted: {status:?}")),
        }
    }
}
