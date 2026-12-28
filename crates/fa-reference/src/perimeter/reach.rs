//! Could one account change or read one file, judging by the file system?
//!
//! An untrusted actor stays behind a gate only if its account cannot touch what
//! the gate depends on. This module answers that for one account and one path
//! from owners and permission bits, following every folder and link on the way.
//!
//! It reads metadata and changes nothing. Access lists, capabilities, network
//! file servers and files that are already open can grant more than the bits
//! show, so [`Answer::Closed`] means closed by owners and bits, at the moment of
//! the look. It is not a permit and not proof of isolation.

use std::collections::{BTreeSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

#[cfg(test)]
mod tests;

/// Names followed for one path, including those that links add.
pub const MAX_STEPS: usize = 256;
/// Entries of one folder that [`change_inside`] looks at.
pub const MAX_ENTRIES: usize = 16_384;

const READ: u32 = 0o4;
const WRITE: u32 = 0o2;
const SEARCH: u32 = 0o1;
/// In such a folder only the owner of an entry, or of the folder, may replace it.
const STICKY: u32 = 0o1000;

/// The account an actor runs as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    uid: u32,
    gid: u32,
    groups: Option<BTreeSet<u32>>,
}

impl Account {
    /// `groups` are its further groups. `None` means that nobody has said, and
    /// then a file that a further group may use is never called closed.
    #[must_use]
    pub const fn new(uid: u32, gid: u32, groups: Option<BTreeSet<u32>>) -> Self {
        Self { uid, gid, groups }
    }

    /// What the permission bits alone say. The first class that fits decides,
    /// even when a later one would allow more.
    fn granted(&self, entry: &Entry, bits: u32) -> Grant {
        let holds = |shift: u32| (entry.mode >> shift) & bits == bits;
        let yes = |held: bool| if held { Grant::Yes } else { Grant::No };
        if self.uid == entry.uid {
            return yes(holds(6));
        }
        if self.gid == entry.gid {
            return yes(holds(3));
        }
        match &self.groups {
            Some(groups) if groups.contains(&entry.gid) => yes(holds(3)),
            Some(_) => yes(holds(0)),
            None => match (holds(3), holds(0)) {
                (true, true) => Grant::Yes,
                (false, false) => Grant::No,
                (true, false) => Grant::IfMember(entry.gid),
                (false, true) => Grant::UnlessMember(entry.gid),
            },
        }
    }

    /// An owner may change the bits, so they do not hold it back.
    fn may(&self, entry: &Entry, bits: u32) -> Grant {
        if self.uid == entry.uid {
            Grant::Yes
        } else {
            self.granted(entry, bits)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grant {
    No,
    IfMember(u32),
    UnlessMember(u32),
    Yes,
}

impl Grant {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, unsure) => unsure,
            (unsure, _) => unsure,
        }
    }

    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, unsure) => unsure,
            (unsure, _) => unsure,
        }
    }

    fn by(self, by: By, path: &Path) -> Answer {
        let way = || Way {
            path: path.to_owned(),
            by,
        };
        match self {
            Self::No => Answer::Closed,
            Self::Yes => Answer::Open(way()),
            Self::IfMember(group) | Self::UnlessMember(group) => {
                Answer::Unknown { group, way: way() }
            }
        }
    }
}

/// What lets the account in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// It is the system's administrator; no bits hold it back.
    Administrator,
    /// It owns the entry and may change its bits.
    Owner,
    /// It may write to the entry.
    Write,
    /// It may put something else in place of an entry of this folder.
    Replace,
    /// It may read the file, or list or enter the folder.
    Read,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// The entry whose owner or bits let the account in.
    pub path: PathBuf,
    pub by: By,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Closed,
    /// It depends on whether the account is in this group, and nobody has said.
    Unknown {
        group: u32,
        way: Way,
    },
    Open(Way),
}

impl Answer {
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        matches!(self, Self::Closed)
    }

    /// The more open of two answers, and the first of two equal ones.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        match (&self, &other) {
            (Self::Open(_), _) | (_, Self::Closed) => self,
            (Self::Closed, _) | (_, Self::Open(_)) => other,
            (Self::Unknown { .. }, Self::Unknown { .. }) => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Link(PathBuf),
    /// A file, a socket or anything else that holds no entries.
    Other,
}

/// One name in the file system: who owns it and its permission bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub uid: u32,
    pub gid: u32,
    pub mode: u32,
}

/// Where the entries are read from.
pub trait Entries {
    /// The entry with this name itself, never what a link points to.
    ///
    /// # Errors
    /// Whatever keeps the caller from seeing it. Nothing is then concluded.
    fn look(&self, path: &Path) -> io::Result<Entry>;

    /// The names directly inside a folder, at most one more than `most`.
    ///
    /// # Errors
    /// Whatever keeps the caller from listing it.
    fn names(&self, folder: &Path, most: usize) -> io::Result<Vec<OsString>>;
}

/// The real file system.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

#[cfg(unix)]
impl Entries for Disk {
    fn look(&self, path: &Path) -> io::Result<Entry> {
        use std::os::unix::fs::MetadataExt;
        let metadata = std::fs::symlink_metadata(path)?;
        let kind = if metadata.is_symlink() {
            Kind::Link(std::fs::read_link(path)?)
        } else if metadata.is_dir() {
            Kind::Folder
        } else {
            Kind::Other
        };
        Ok(Entry {
            kind,
            uid: metadata.uid(),
            gid: metadata.gid(),
            mode: metadata.mode() & 0o7777,
        })
    }

    fn names(&self, folder: &Path, most: usize) -> io::Result<Vec<OsString>> {
        std::fs::read_dir(folder)?
            .take(most.saturating_add(1))
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect()
    }
}

/// Where a path ends, and what the account could do on the way there.
struct Arrival {
    path: PathBuf,
    entry: Entry,
    /// Whether the account gets as far as the entry.
    reach: Grant,
    /// Whether it could make the path lead somewhere else.
    divert: Answer,
}

fn names_of(path: &Path) -> impl DoubleEndedIterator<Item = &OsStr> {
    path.components().filter_map(|part| match part {
        Component::Normal(name) => Some(name),
        Component::ParentDir => Some(OsStr::new("..")),
        Component::RootDir | Component::CurDir | Component::Prefix(_) => None,
    })
}

fn arrive(entries: &impl Entries, account: &Account, path: &Path) -> io::Result<Arrival> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "the path must start at the root folder",
        ));
    }
    let root = PathBuf::from("/");
    let mut rest: VecDeque<OsString> = names_of(path).map(OsStr::to_owned).collect();
    let mut arrival = Arrival {
        entry: entries.look(&root)?,
        path: root.clone(),
        reach: Grant::Yes,
        divert: Answer::Closed,
    };
    let mut steps = 0;
    while let Some(name) = rest.pop_front() {
        steps += 1;
        if steps > MAX_STEPS {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "the path has too many steps or its links lead in a circle",
            ));
        }
        let folder = &arrival.entry;
        let inside = arrival.reach.and(account.may(folder, SEARCH));
        if name == ".." {
            arrival.path.pop();
            arrival.entry = entries.look(&arrival.path)?;
            arrival.reach = inside;
            continue;
        }
        let next = arrival.path.join(&name);
        let entry = entries.look(&next)?;
        let protected =
            folder.mode & STICKY != 0 && account.uid != folder.uid && account.uid != entry.uid;
        if !protected {
            let replace = inside.and(account.may(folder, WRITE));
            let by = if account.uid == folder.uid {
                By::Owner
            } else {
                By::Replace
            };
            arrival.divert = arrival.divert.or(replace.by(by, &arrival.path));
        }
        arrival.reach = inside;
        if let Kind::Link(target) = entry.kind {
            for name in names_of(&target).rev() {
                rest.push_front(name.to_owned());
            }
            if target.is_absolute() {
                arrival.path.clone_from(&root);
                arrival.entry = entries.look(&root)?;
            }
            continue;
        }
        arrival.path = next;
        arrival.entry = entry;
    }
    Ok(arrival)
}

const fn administrator(path: PathBuf) -> Answer {
    Answer::Open(Way {
        path,
        by: By::Administrator,
    })
}

/// Could the account change what this path leads to: write to it, or put
/// something else in its place or in the place of a folder or link before it?
///
/// # Errors
/// If any entry on the way cannot be seen, or the path is not absolute.
pub fn change(entries: &impl Entries, account: &Account, path: &Path) -> io::Result<Answer> {
    let end = arrive(entries, account, path)?;
    if account.uid == 0 {
        return Ok(administrator(end.path));
    }
    let bits = if end.entry.kind == Kind::Folder {
        WRITE | SEARCH
    } else {
        WRITE
    };
    let by = if account.uid == end.entry.uid {
        By::Owner
    } else {
        By::Write
    };
    let write = end.reach.and(account.may(&end.entry, bits));
    Ok(end.divert.or(write.by(by, &end.path)))
}

/// Like [`change`], and also for every entry directly inside the folder.
/// An entry that disappears during the look is left out.
///
/// # Errors
/// As [`change`], or if the folder cannot be listed or holds too many entries.
pub fn change_inside(
    entries: &impl Entries,
    account: &Account,
    folder: &Path,
) -> io::Result<Answer> {
    let mut answer = change(entries, account, folder)?;
    let names = entries.names(folder, MAX_ENTRIES)?;
    if names.len() > MAX_ENTRIES {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "the folder holds too many entries to look at",
        ));
    }
    for name in names {
        let path = folder.join(name);
        match change(entries, account, &path) {
            Ok(found) => answer = answer.or(found),
            Err(error)
                if error.kind() == ErrorKind::NotFound
                    && matches!(entries.look(&path), Err(gone) if gone.kind() == ErrorKind::NotFound) =>
                {}
            Err(error) => return Err(error),
        }
    }
    Ok(answer)
}

/// Could the account read this file, or list or enter this folder?
///
/// # Errors
/// If any entry on the way cannot be seen, or the path is not absolute.
pub fn read(entries: &impl Entries, account: &Account, path: &Path) -> io::Result<Answer> {
    let end = arrive(entries, account, path)?;
    if account.uid == 0 {
        return Ok(administrator(end.path));
    }
    let mut may = account.may(&end.entry, READ);
    if end.entry.kind == Kind::Folder {
        may = may.or(account.may(&end.entry, SEARCH));
    }
    let by = if account.uid == end.entry.uid {
        By::Owner
    } else {
        By::Read
    };
    Ok(end.reach.and(may).by(by, &end.path))
}
