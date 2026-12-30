//! The real approved packages in Cargo's real store, and one of them copied and changed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::admission::{Policy, parse_policy};
use crate::unpacked_packages::{check, folders};

const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu"];

fn policy(root: &Path) -> Policy {
    let bytes = fs::read(root.join("registry/dependency_policy.json")).expect("policy");
    parse_policy(&bytes).expect("the current policy is complete")
}

fn in_the_store(root: &Path) -> BTreeMap<(String, String), PathBuf> {
    crate::fetch_packages(root).expect("the approved packages are in Cargo's local store");
    let mut found = BTreeMap::new();
    for target in TARGETS {
        let metadata = crate::collect_metadata(root, target).expect("real Cargo metadata");
        found.extend(folders(&metadata).expect("readable"));
    }
    found
}

#[test]
fn all_nine_packages_are_what_their_archives_hold() {
    let root = crate::workspace_root().expect("actual invocation workspace");
    assert_eq!(
        check(&in_the_store(&root), &policy(&root).external),
        Ok("9 packages with 653 files are what the approved archives hold".to_owned())
    );
}

/// A store with one package, laid out as Cargo lays out its own.
struct Store {
    root: PathBuf,
    package: (String, String),
}

impl Store {
    fn new(label: &str, original: &Path, package: &(String, String)) -> Self {
        let root = std::env::temp_dir().join(format!("fa-store-{}-{label}", std::process::id()));
        fs::create_dir(&root).expect("a new folder");
        let store = Self {
            root,
            package: package.clone(),
        };
        copy(original, &store.folder());
        let archive = store.archive();
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let index = original.parent().unwrap();
        let kept = index
            .parent()
            .and_then(Path::parent)
            .unwrap()
            .join("cache")
            .join(index.file_name().unwrap())
            .join(archive.file_name().unwrap());
        fs::copy(kept, archive).expect("Cargo keeps the archive");
        store
    }

    fn name(&self) -> String {
        format!("{}-{}", self.package.0, self.package.1)
    }

    fn folder(&self) -> PathBuf {
        self.root.join("registry/src/index").join(self.name())
    }

    fn archive(&self) -> PathBuf {
        self.root
            .join("registry/cache/index")
            .join(format!("{}.crate", self.name()))
    }

    fn check(&self, policy: &Policy) -> Result<String, String> {
        check(
            &BTreeMap::from([(self.package.clone(), self.folder())]),
            &policy.external,
        )
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

type Change = fn(&Store);

#[test]
fn a_package_that_was_changed_after_cargo_unpacked_it_is_refused() {
    let root = crate::workspace_root().expect("actual invocation workspace");
    let policy = policy(&root);
    let (package, original) = in_the_store(&root)
        .into_iter()
        .find(|((name, _), _)| name == "cfg-if")
        .expect("the smallest approved package");
    let cases: [(&str, Change, &str); 7] = [
        (
            "byte",
            |store| {
                let file = store.folder().join("src/lib.rs");
                let text = fs::read_to_string(&file).unwrap();
                fs::write(&file, format!("{text} ")).unwrap();
            },
            "src/lib.rs was changed",
        ),
        // Cargo would run it: a build script needs no line in the manifest.
        (
            "script",
            |store| fs::write(store.folder().join("build.rs"), "fn main() {}").unwrap(),
            "build.rs is not in its archive",
        ),
        (
            "missing",
            |store| fs::remove_file(store.folder().join("LICENSE-MIT")).unwrap(),
            "LICENSE-MIT is missing",
        ),
        (
            "archive",
            |store| {
                let mut bytes = fs::read(store.archive()).unwrap();
                bytes.push(0);
                fs::write(store.archive(), bytes).unwrap();
            },
            "has the checksum",
        ),
        (
            "no-archive",
            |store| fs::remove_file(store.archive()).unwrap(),
            "cannot read its archive",
        ),
        (
            "link",
            |store| {
                let file = store.folder().join("src/lib.rs");
                let elsewhere = store.root.join("lib.rs");
                fs::rename(&file, &elsewhere).unwrap();
                std::os::unix::fs::symlink(&elsewhere, &file).unwrap();
            },
            "src/lib.rs is neither a file nor a folder",
        ),
        (
            "both",
            // A changed copy does not pass because its archive was changed with it.
            |store| {
                fs::write(store.folder().join("src/lib.rs"), "").unwrap();
                fs::write(store.archive(), "").unwrap();
            },
            "has the checksum",
        ),
    ];
    for (label, change, cause) in cases {
        let store = Store::new(label, &original, &package);
        let intact = store.check(&policy);
        assert_eq!(
            intact,
            Ok("1 packages with 14 files are what the approved archives hold".to_owned()),
            "{label}"
        );
        change(&store);
        let refusal = store.check(&policy).expect_err(label);
        assert!(
            refusal.starts_with("cfg-if 1.0.5 is not what was approved: ")
                && refusal.contains(cause),
            "{label}: {refusal}"
        );
    }
}

#[test]
fn a_package_without_a_row_is_refused() {
    let root = crate::workspace_root().expect("actual invocation workspace");
    let mut policy = policy(&root);
    let store = in_the_store(&root);
    policy.external.retain(|row| row.name != "digest");
    assert_eq!(
        check(&store, &policy.external),
        Err("No row approves digest 0.11.3".to_owned())
    );
}
