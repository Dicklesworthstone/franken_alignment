//! The proofs about the ledger under `formal/`, checked where Lean is installed.
//!
//! Lean is no part of the build and is never fetched. Without it only the text of the
//! proofs is read, and the answer is a skip with its reason, never a pass.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FOLDER: &str = "formal";
/// What the model's walk printed when it was saved. `ledger_walk.rs` replays it.
const WALK: &str = "crates/fa-reference/tests/fixtures/ledger_walk.txt";
const MAX_FILES: usize = 64;

/// Words that leave a proof open or make Lean accept something without a proof.
const UNPROVEN: [&str; 8] = [
    "sorry",
    "admit",
    "axiom",
    "native_decide",
    "unsafe",
    "extern",
    "implemented_by",
    "skipKernelTC",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Checked,
    Skipped(String),
}

/// The Lake of exactly the version that `formal/lean-toolchain` names. Asking `elan`
/// for it instead would download a version that is missing.
pub fn installed_lake(root: &Path) -> Result<Result<PathBuf, String>, String> {
    let file = root.join(FOLDER).join("lean-toolchain");
    let pinned = fs::read_to_string(&file)
        .map_err(|error| format!("Cannot read {}: {error}", file.display()))?;
    let home = env::var_os("ELAN_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".elan")));
    Ok(lake_in(home, pinned.trim()))
}

fn lake_in(elan: Option<PathBuf>, pinned: &str) -> Result<PathBuf, String> {
    let folder = pinned.replace('/', "--").replace(':', "---");
    let lake = elan
        .ok_or_else(|| format!("{pinned} is not installed: no home folder is set"))?
        .join("toolchains")
        .join(folder)
        .join("bin/lake");
    if lake.is_file() {
        Ok(lake)
    } else {
        Err(format!("{pinned} is not installed at {}", lake.display()))
    }
}

/// Runs Lake in `formal/` and returns what it printed.
pub fn run_lake(root: &Path, lake: &Path, arguments: &[&str]) -> Result<Vec<u8>, String> {
    println!("EXECUTE {} {}", lake.display(), arguments.join(" "));
    let mut path = lake.parent().map(OsString::from).unwrap_or_default();
    if let Some(rest) = env::var_os("PATH") {
        path.push(":");
        path.push(rest);
    }
    let output = Command::new(lake)
        .args(arguments)
        .current_dir(root.join(FOLDER))
        .env("PATH", path)
        .output()
        .map_err(|error| format!("Cannot execute {}: {error}", lake.display()))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(format!(
        "lake {} failed: {}\n{}{}",
        arguments.join(" "),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// `lake` is how to run Lake, or why it cannot be run.
pub fn check(
    root: &Path,
    lake: Result<impl Fn(&[&str]) -> Result<Vec<u8>, String>, String>,
) -> Result<Outcome, String> {
    let mut files = Vec::new();
    lean_files(&root.join(FOLDER), &mut files)?;
    if files.is_empty() {
        return Err("There is no Lean file under formal/".into());
    }
    for file in &files {
        let text = fs::read_to_string(file)
            .map_err(|error| format!("Cannot read {}: {error}", file.display()))?;
        if let Some((line, word)) = unproven(&text) {
            return Err(format!(
                "{}:{line}: `{word}` leaves something without a proof",
                file.display()
            ));
        }
    }
    let lake = match lake {
        Ok(lake) => lake,
        Err(reason) => return Ok(Outcome::Skipped(reason)),
    };
    let built = lake(&["build"])?;
    print!("{}", String::from_utf8_lossy(&built));
    let walk = lake(&["env", "lean", "--run", "Walk.lean"])?;
    let saved =
        fs::read(root.join(WALK)).map_err(|error| format!("Cannot read {WALK}: {error}"))?;
    if walk != saved {
        return Err(format!(
            "The model now takes another walk than the one saved in {WALK}, so the Rust ledger was compared with an older model"
        ));
    }
    Ok(Outcome::Checked)
}

fn lean_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let cannot = |error: std::io::Error| format!("Cannot list {}: {error}", folder.display());
    for entry in fs::read_dir(folder).map_err(cannot)? {
        let entry = entry.map_err(cannot)?;
        let path = entry.path();
        // Lake's own folder holds what it built.
        if entry.file_name() == ".lake" {
            continue;
        }
        if entry.file_type().map_err(cannot)?.is_dir() {
            lean_files(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "lean")
        {
            files.push(path);
        }
        if files.len() > MAX_FILES {
            return Err(format!("More than {MAX_FILES} Lean files under formal/"));
        }
    }
    files.sort();
    Ok(())
}

/// The first such word outside of comments and strings, with its line.
fn unproven(text: &str) -> Option<(usize, &'static str)> {
    let mut depth = 0_usize;
    let mut quoted = false;
    for (index, line) in text.lines().enumerate() {
        let mut code = String::new();
        let mut rest = line;
        while let Some(next) = rest.chars().next() {
            let mut taken = next.len_utf8();
            if quoted {
                if next == '\\' {
                    taken += rest[taken..].chars().next().map_or(0, char::len_utf8);
                }
                quoted = next != '"';
            } else if rest.starts_with("/-") {
                depth += 1;
                taken = 2;
            } else if depth > 0 {
                if rest.starts_with("-/") {
                    depth -= 1;
                    taken = 2;
                }
            } else if rest.starts_with("--") {
                break;
            } else {
                quoted = next == '"';
                code.push(next);
            }
            rest = &rest[taken..];
        }
        let found = code
            .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
            .find_map(|word| UNPROVEN.into_iter().find(|unproven| *unproven == word));
        if let Some(word) = found {
            return Some((index + 1, word));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const PROOF: &str = "theorem one : 1 = 1 := rfl\n";

    struct Folder(PathBuf);

    impl Folder {
        fn with(proof: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = env::temp_dir().join(format!(
                "fa-formal-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let walk = root.join(WALK);
            fs::create_dir_all(root.join("formal/Proofs")).unwrap();
            fs::create_dir_all(walk.parent().unwrap()).unwrap();
            fs::write(root.join("formal/Proofs/One.lean"), proof).unwrap();
            fs::write(walk, "new 1 = ok\n").unwrap();
            Self(root)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    type Lake = fn(&[&str]) -> Result<Vec<u8>, String>;

    fn accepts(arguments: &[&str]) -> Result<Vec<u8>, String> {
        Ok(match arguments {
            ["build"] => b"Build completed successfully\n".to_vec(),
            _ => b"new 1 = ok\n".to_vec(),
        })
    }

    fn refuses_a_proof(arguments: &[&str]) -> Result<Vec<u8>, String> {
        match arguments {
            ["build"] => Err("lake build failed".into()),
            _ => accepts(arguments),
        }
    }

    fn walks_elsewhere(arguments: &[&str]) -> Result<Vec<u8>, String> {
        match arguments {
            ["build"] => accepts(arguments),
            _ => Ok(b"new 1 = Limit\n".to_vec()),
        }
    }

    #[test]
    fn a_missing_lean_is_a_skip_and_an_installed_one_decides() {
        let folder = Folder::with(PROOF);
        let missing: Result<Lake, _> = Err("not installed".to_owned());
        assert_eq!(
            check(&folder.0, missing),
            Ok(Outcome::Skipped("not installed".into()))
        );
        assert_eq!(check(&folder.0, Ok(accepts)), Ok(Outcome::Checked));
        assert_eq!(
            check(&folder.0, Ok(refuses_a_proof)),
            Err("lake build failed".into())
        );
        let other = check(&folder.0, Ok(walks_elsewhere)).unwrap_err();
        assert!(other.contains("another walk"), "{other}");
    }

    #[test]
    fn an_open_proof_is_refused_even_without_lean() {
        let missing = || Err::<Lake, _>("not installed".to_owned());
        for word in UNPROVEN {
            let open = Folder::with(&format!("{PROOF}theorem two : 1 = 2 := by {word}\n"));
            let error = check(&open.0, missing()).unwrap_err();
            assert!(error.contains(&format!("One.lean:2: `{word}`")), "{error}");
            // The same word in a comment, in a text or inside of a name proves nothing wrong.
            let named = Folder::with(&format!(
                "/- no {word} /- nor {word} -/\n{word} -/ {PROOF}-- {word}\ndef a_{word} := \"\\\"{word}\"\n"
            ));
            assert_eq!(
                check(&named.0, missing()),
                Ok(Outcome::Skipped("not installed".into()))
            );
        }
        let folder = Folder::with(PROOF);
        fs::remove_file(folder.0.join("formal/Proofs/One.lean")).unwrap();
        assert!(check(&folder.0, missing()).is_err());
    }

    #[test]
    fn only_the_pinned_version_is_used() {
        let folder = Folder::with(PROOF);
        let bin = folder.0.join("toolchains/leanprover--lean4---v4.37.1/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("lake"), "").unwrap();
        let elan = Some(folder.0.clone());
        assert_eq!(
            lake_in(elan.clone(), "leanprover/lean4:v4.37.1"),
            Ok(bin.join("lake"))
        );
        assert!(lake_in(elan, "leanprover/lean4:v4.37.2").is_err());
        assert!(lake_in(None, "leanprover/lean4:v4.37.1").is_err());
    }
}
