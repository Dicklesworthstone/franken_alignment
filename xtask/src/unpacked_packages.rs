//! The packages from outside, as they lie on this machine (FA-054, plan section 19.8).
//!
//! Cargo compares a download with the approved checksum when it unpacks it, and never
//! again. Whoever changes the unpacked copy later changes what is built, and nothing says
//! so. This check takes the archive that Cargo keeps, compares it with the checksum of
//! the approved row, unpacks it anew and compares every file with the copy that Cargo
//! builds from.
//!
//! It runs before the build. Somebody who changes a file between the two is not found.
//! Neither is a changed Cargo, compiler, `tar` or hash tool.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::external_rows::ExternalRow;
use crate::json::{Json, Limits, parse};
use crate::source_snapshot;

/// Cargo's note that it unpacked everything. The archive does not hold it.
const MARKER: &str = ".cargo-ok";
const ARCHIVE_LIMIT: u64 = 64 * 1024 * 1024;
const FILE_LIMIT: usize = 20_000;

/// The folder of every package from outside in this graph, by name and version.
pub fn folders(metadata: &[u8]) -> Result<BTreeMap<(String, String), PathBuf>, String> {
    let document = parse(metadata, Limits::default())
        .map_err(|error| format!("Metadata parse failed: {error}"))?;
    let packages = document
        .get("packages")
        .and_then(Json::as_array)
        .ok_or("Metadata packages missing")?;
    let mut folders = BTreeMap::new();
    for package in packages {
        let word = |name: &str| {
            package
                .get(name)
                .and_then(Json::as_str)
                .ok_or_else(|| format!("Metadata has no `{name}` for a package"))
        };
        if package.get("source").and_then(Json::as_str).is_none() {
            continue;
        }
        let folder = Path::new(word("manifest_path")?)
            .parent()
            .ok_or("Manifest path has no folder")?;
        folders.insert(
            (word("name")?.to_owned(), word("version")?.to_owned()),
            folder.to_path_buf(),
        );
    }
    Ok(folders)
}

/// Compares every one of them with its approved archive.
pub fn check(
    folders: &BTreeMap<(String, String), PathBuf>,
    rows: &[ExternalRow],
) -> Result<String, String> {
    let mut files = 0;
    for ((name, version), folder) in folders {
        let row = rows
            .iter()
            .find(|row| row.name == *name && row.version == *version)
            .ok_or_else(|| format!("No row approves {name} {version}"))?;
        files += compare(folder, &row.checksum)
            .map_err(|error| format!("{name} {version} is not what was approved: {error}"))?;
    }
    Ok(format!(
        "{} packages with {files} files are what the approved archives hold",
        folders.len()
    ))
}

/// A folder of our own that goes away again.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = env::temp_dir().join(format!(
            "fa-unpacked-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&folder)?;
        Ok(Self(folder))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `copy` is `…/registry/src/<index>/<package>`. Its archive is
/// `…/registry/cache/<index>/<package>.crate`. Returns the number of files.
fn compare(copy: &Path, checksum: &str) -> Result<usize, String> {
    let name = |path: Option<&Path>| {
        path.and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .ok_or_else(|| format!("{} is no folder of Cargo's store", copy.display()))
    };
    let index = copy.parent();
    let (package, index_name) = (name(Some(copy))?, name(index)?);
    let archive = index
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("Cargo's store has no root")?
        .join("cache")
        .join(index_name)
        .join(format!("{package}.crate"));

    let mut bytes = Vec::new();
    fs::File::open(&archive)
        .and_then(|file| file.take(ARCHIVE_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("cannot read its archive {}: {error}", archive.display()))?;
    if bytes.len() as u64 > ARCHIVE_LIMIT {
        return Err(format!("its archive exceeds {ARCHIVE_LIMIT} bytes"));
    }
    let digest = source_snapshot::operator_bytes_digest(&bytes)?;
    if digest != checksum {
        return Err(format!(
            "its archive {} has the checksum {digest}, not {checksum}",
            archive.display()
        ));
    }

    // Only the bytes that were just compared are unpacked, and not where Cargo looks.
    let scratch = Scratch::new().map_err(|error| format!("cannot unpack: {error}"))?;
    let approved = scratch.0.join("package.crate");
    let unpacked = scratch.0.join("unpacked");
    fs::write(&approved, &bytes)
        .and_then(|()| fs::create_dir(&unpacked))
        .map_err(|error| format!("cannot unpack: {error}"))?;
    let output = Command::new("tar")
        .arg("-xzf")
        .arg(&approved)
        .arg("-C")
        .arg(&unpacked)
        .output()
        .map_err(|error| format!("cannot execute tar: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "tar refused its archive: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let approved = unpacked.join(&package);
    let expected = files(&approved)?;
    let mut found = files(copy)?;
    found.remove(Path::new(MARKER));
    if let Some(file) = expected.difference(&found).next() {
        return Err(format!("{} is missing", file.display()));
    }
    if let Some(file) = found.difference(&expected).next() {
        return Err(format!("{} is not in its archive", file.display()));
    }
    for file in &expected {
        let read = |folder: &Path| {
            fs::read(folder.join(file))
                .map_err(|error| format!("cannot read {}: {error}", file.display()))
        };
        if read(&approved)? != read(copy)? {
            return Err(format!("{} was changed", file.display()));
        }
    }
    Ok(expected.len())
}

/// Every regular file below `root`. A link or a device has no place in a package.
fn files(root: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let cannot = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    let mut found = BTreeSet::new();
    let mut waiting = vec![root.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for entry in fs::read_dir(&folder).map_err(|error| cannot(&folder, error))? {
            let entry = entry.map_err(|error| cannot(&folder, error))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|error| cannot(&path, error))?;
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_path_buf();
            if kind.is_dir() {
                waiting.push(path);
            } else if kind.is_file() {
                found.insert(relative);
            } else {
                return Err(format!(
                    "{} is neither a file nor a folder",
                    relative.display()
                ));
            }
            if found.len() + waiting.len() > FILE_LIMIT {
                return Err(format!("it has more than {FILE_LIMIT} entries"));
            }
        }
    }
    Ok(found)
}
