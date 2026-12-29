//! The built `xtask registry-check` on a copy of the real registry (FA-003).
//! One file is changed at a time and put back, so each refusal has one cause.
//! Green says that the references hold together, not that a claim is true.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const INVARIANTS: &str = "registry/invariants.json";
const ROADMAP: &str = "registry/roadmap.json";
const LIMIT: u64 = 4 * 1024 * 1024;

/// What the registry refers to, and nothing else of the checkout.
const REFERRED: [&str; 6] = [
    "registry",
    "artifacts",
    "docs",
    "crates/fa-reference",
    "xtask/src",
    "IMPLEMENTATION_STATUS.md",
];

struct Checkout(PathBuf);

impl Checkout {
    fn copy(name: &str) -> Self {
        // Cargo runs this in the xtask crate.
        let source = fs::canonicalize("..").unwrap();
        let root = std::env::temp_dir().join(format!("fa-{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let checkout = Self(root);
        for referred in REFERRED
            .into_iter()
            .chain(["Cargo.toml", "xtask/Cargo.toml"])
        {
            copy(&source.join(referred), &checkout.0.join(referred));
        }
        checkout
    }

    /// Whether it passed, and everything that it refused.
    fn check(&self) -> (bool, Vec<String>) {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("registry-check")
            .current_dir(&self.0)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        let (out, err) = (text(output.stdout), text(output.stderr));
        let passed = out.contains("PASS registry_core");
        assert_eq!(passed, output.status.success(), "{out}\n{err}");
        assert_eq!(passed, out.contains("REGISTRY files=5 bytes="), "{out}");
        if passed {
            print!("{out}");
        }
        let refused = err.lines().filter(|line| line.starts_with("REFUSE "));
        (passed, refused.map(str::to_owned).collect())
    }

    fn passes(&self) {
        assert_eq!(self.check(), (true, vec![]));
    }

    fn refuses(&self, file: &str, id: &str, code: &str) -> Vec<String> {
        let (passed, refused) = self.check();
        let expected = format!("REFUSE registry[{file}] {id} {code} ");
        assert!(!passed);
        assert!(
            refused.iter().any(|line| line.starts_with(&expected)),
            "{expected}: {refused:?}"
        );
        refused
    }

    /// `changed` in place of the file, for as long as `check` runs.
    fn with(&self, file: &str, changed: &[u8], check: impl FnOnce(&Self)) {
        let path = self.0.join(file);
        let before = fs::read(&path).unwrap();
        fs::write(&path, changed).unwrap();
        check(self);
        fs::write(&path, before).unwrap();
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove the copy that this test made");
    }
}

fn copy(source: &Path, target: &Path) {
    if source.is_dir() {
        fs::create_dir_all(target).unwrap();
        for entry in fs::read_dir(source).unwrap() {
            let name = entry.unwrap().file_name();
            copy(&source.join(&name), &target.join(&name));
        }
    } else {
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(source, target).unwrap();
    }
}

fn once(text: &str, old: &str, new: &str) -> String {
    assert_eq!(text.matches(old).count(), 1, "{old}");
    text.replace(old, new)
}

/// `new` for `old` in the row of the packet, where it stands once.
fn in_packet(roadmap: &str, id: &str, old: &str, new: &str) -> String {
    let row = roadmap.find(&format!("\"id\": \"{id}\"")).unwrap();
    let end = row + 1 + roadmap[row + 1..].find("\"id\": ").unwrap();
    let changed = once(&roadmap[row..end], old, new);
    format!("{}{changed}{}", &roadmap[..row], &roadmap[end..])
}

#[test]
fn the_built_checker_names_each_planted_fault_and_passes_the_real_registry() {
    let checkout = Checkout::copy("registry-faults");
    checkout.passes();
    let (roadmap, invariants) = (checkout.text(ROADMAP), checkout.text(INVARIANTS));

    // An ID that is gone is missed by everything that refers to it.
    let gone = once(
        &invariants,
        "\"id\": \"FA-INV-019\"",
        "\"id\": \"FA-INV-919\"",
    );
    checkout.with(INVARIANTS, gone.as_bytes(), |copy| {
        copy.refuses(ROADMAP, "FA-003", "unknown_invariant");
    });

    let dangling = in_packet(&roadmap, "FA-003", "\"FA-002\"", "\"FA-999\"");
    checkout.with(ROADMAP, dangling.as_bytes(), |copy| {
        let refused = copy.refuses(ROADMAP, "FA-003", "unknown_dependency");
        assert_eq!(refused.len(), 1, "{refused:?}");
    });
    // The same change with a packet that exists is allowed.
    let other = in_packet(&roadmap, "FA-003", "\"FA-002\"", "\"FA-004\"");
    checkout.with(ROADMAP, other.as_bytes(), Checkout::passes);

    let check = "src/reducer.rs::tests::actor_statement_not_a_reducer_input";
    let absent = once(&invariants, check, &check.replace("reducer.rs", "gone.rs"));
    checkout.with(INVARIANTS, absent.as_bytes(), |copy| {
        let refused = copy.refuses(INVARIANTS, "FA-INV-031", "reference_source_missing");
        assert_eq!(refused.len(), 1, "{refused:?}");
    });
    checkout.passes();
}

#[test]
fn input_that_cannot_be_read_is_never_taken_for_an_empty_registry() {
    let checkout = Checkout::copy("registry-input");
    let roadmap = checkout.text(ROADMAP);
    let only = |copy: &Checkout, code: &str| {
        let refused = copy.refuses(ROADMAP, "<document>", code);
        assert_eq!(refused.len(), 1, "{refused:?}");
    };

    // Malformed is something else than a reference to nothing.
    let cut = &roadmap.as_bytes()[..roadmap.len() / 2];
    checkout.with(ROADMAP, cut, |copy| only(copy, "invalid_json"));

    // Spaces after the document change nothing, up to the limit.
    let mut padded = roadmap.clone().into_bytes();
    padded.resize(usize::try_from(LIMIT).unwrap(), b' ');
    checkout.with(ROADMAP, &padded, Checkout::passes);
    padded.push(b' ');
    checkout.with(ROADMAP, &padded, |copy| only(copy, "input_too_large"));

    let path = checkout.0.join(ROADMAP);
    fs::remove_file(&path).unwrap();
    only(&checkout, "read_failed");
    // It is there, but it is no file.
    fs::create_dir(&path).unwrap();
    only(&checkout, "read_failed");
    fs::remove_dir(&path).unwrap();
    fs::write(&path, roadmap).unwrap();
    checkout.passes();
}
