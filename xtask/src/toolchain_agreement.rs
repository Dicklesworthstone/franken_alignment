//! Do two machines build with the same compiler? (Packet FA-055, plan §2.2.)
//!
//! The version text of a compiler does not answer that. A `cargo` that somebody replaced with a script
//! still prints the right version, and a flag in one machine's own settings changes the code without a
//! trace in any file of this repository. So a machine records four kinds of facts:
//!
//! - what rustc, Cargo, rustfmt and Clippy say about themselves, which must all be the same nightly;
//! - the SHA-256 of every file of these components and of the standard library, documentation excepted;
//! - every Cargo setting and environment variable that can change what is built;
//! - the assembly that rustc makes of one small program.
//!
//! Two records agree when all of that is equal and they come from two machines. The record does not say
//! that the files are the ones the Rust project published, and it does not cover the linker or the system
//! libraries. `Cargo.toml` and `Cargo.lock` belong to the frozen source, not to the machine.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::json::{self, Json};
use crate::toolchain_identity;

const SCHEMA: &str = "fa.toolchain_identity/1";
const START: &str = r#"{"schema":"fa.toolchain_identity/1""#;
/// Far above the files of a real component; a longer list is not a component's list.
const MAX_FILES: usize = 4_096;
const MACHINE_ID: &str = "/etc/machine-id";
/// The number in `/etc/machine-id` is meant to stay on its machine, so only this mixture leaves it.
const MACHINE_SALT: &str = "franken_alignment toolchain identity 1\n";

/// Arithmetic, a loop that can use vector instructions, and library code that is compiled anew here.
const PROGRAM: &str = r"
pub fn weigh(scores: &[f32], weights: &[f32]) -> f32 {
    scores.iter().zip(weights).map(|(score, weight)| score * weight).sum()
}
pub fn spend(left: u64, cost: u64) -> Option<u64> {
    left.checked_sub(cost)
}
pub fn middle(values: &mut [u64]) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}
pub fn letters(text: &str) -> std::collections::BTreeMap<char, usize> {
    let mut found = std::collections::BTreeMap::new();
    for letter in text.chars() {
        *found.entry(letter).or_insert(0) += 1;
    }
    found
}
";

/// What a record needs from the machine it is made on.
pub trait Machine {
    /// The standard output of a program that ended with success.
    fn output(&self, program: &str, arguments: &[&str], input: &[u8]) -> Result<Vec<u8>, String>;
    fn read(&self, path: &Path) -> Result<Vec<u8>, String>;
    fn file_digest(&self, folder: &Path, relative: &str) -> Result<String, String>;
    fn digest(&self, bytes: &[u8]) -> Result<String, String>;
    fn environment(&self) -> Vec<(String, String)>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    machine: String,
    values: BTreeMap<String, String>,
}

impl Record {
    /// One line of JSON, so that a build log can hold it.
    pub fn render(&self) -> String {
        let mut text = format!("{START},\"machine\":");
        quote(&mut text, &self.machine);
        text.push_str(",\"values\":{");
        for (index, (name, value)) in self.values.iter().enumerate() {
            if index > 0 {
                text.push(',');
            }
            quote(&mut text, name);
            text.push(':');
            quote(&mut text, value);
        }
        text.push_str("}}");
        text
    }

    /// Finds the one record in a saved log.
    pub fn find(log: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(log).map_err(|_| "it is not UTF-8 text".to_string())?;
        let mut lines = text.lines().filter(|line| line.starts_with(START));
        let line = lines.next().ok_or("it holds no compiler record")?;
        if lines.next().is_some() {
            return Err("it holds more than one compiler record".into());
        }
        let parsed = json::parse(line.as_bytes(), json::Limits::default())
            .map_err(|error| format!("its record is not valid JSON: {error}"))?;
        let object = parsed.as_object().ok_or("its record is not an object")?;
        if !object.keys().eq(["machine", "schema", "values"]) {
            return Err("its record has other fields than schema, machine and values".into());
        }
        if object["schema"].as_str() != Some(SCHEMA) {
            return Err(format!("its record is not of the form {SCHEMA}"));
        }
        let machine = object["machine"]
            .as_str()
            .filter(|machine| is_digest(machine))
            .ok_or("its record does not name a machine")?;
        let values = object["values"]
            .as_object()
            .ok_or("its record has no values")?
            .iter()
            .map(|(name, value)| match value.as_str() {
                Some(value) => Ok((name.clone(), value.to_string())),
                None => Err(format!("its value `{name}` is not text")),
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            machine: machine.to_string(),
            values,
        })
    }

    fn value(&self, name: &str) -> Result<&str, String> {
        self.values
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| format!("the record lacks `{name}`"))
    }

    /// Is this a whole record of one unmixed nightly, and of the one that was qualified?
    fn check(&self, commit: &str, host: &str) -> Result<(), String> {
        let rustc = self.value("rustc")?;
        toolchain_identity::check_verbose_version(rustc.as_bytes(), commit, host)?;
        let release = line_of(rustc, "release")?;
        for (field, expected) in [("release", release), ("host", host)] {
            let found = self.value(&format!("cargo {field}"))?;
            if found != expected {
                return Err(format!(
                    "mixed nightly: Cargo's {field} is `{found}`, but rustc's is `{expected}`"
                ));
            }
        }
        for tool in ["rustfmt", "clippy"] {
            let version = self.value(tool)?;
            let built_from = version
                .split_once('(')
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .filter(|short| short.len() >= 9)
                .ok_or_else(|| format!("`{version}` does not name the commit of {tool}"))?;
            if !commit.starts_with(built_from) {
                return Err(format!(
                    "mixed nightly: {tool} was built from {built_from}, but rustc from {commit}"
                ));
            }
        }
        for name in ["cargo commit-hash", "cargo commit-date", "cfg", "assembly"] {
            if self.value(name)?.is_empty() {
                return Err(format!("the record's `{name}` is empty"));
            }
        }
        for program in ["cargo", "clippy-driver", "rustc", "rustfmt"] {
            self.value(&format!("file bin/{program}"))?;
        }
        let library = format!("file lib/rustlib/{host}/lib/libstd-");
        for start in ["file lib/librustc_driver-", library.as_str()] {
            if !self.values.keys().any(|name| name.starts_with(start)) {
                return Err(format!("the record lacks `{start}…`"));
            }
        }
        for (name, value) in &self.values {
            if (name.starts_with("file ") || name == "assembly") && !is_digest(value) {
                return Err(format!("the record's `{name}` is not a SHA-256"));
            }
        }
        Ok(())
    }
}

/// Describes the compiler of this machine, or says why it is not the qualified one.
pub fn record(machine: &impl Machine, commit: &str, host: &str) -> Result<Record, String> {
    let ask = |program: &str, arguments: &[&str]| -> Result<String, String> {
        String::from_utf8(machine.output(program, arguments, &[])?)
            .map(|text| text.trim_end().to_string())
            .map_err(|_| format!("{program} {} answered no text", arguments.join(" ")))
    };
    let mut values = BTreeMap::new();
    let rustc = ask("rustc", &["-Vv"])?;
    toolchain_identity::check_verbose_version(rustc.as_bytes(), commit, host)?;
    values.insert("rustc".into(), rustc);
    let cargo = ask("cargo", &["-Vv"])?;
    // Its other lines describe the system it runs on, not Cargo.
    for field in ["release", "commit-hash", "commit-date", "host"] {
        values.insert(format!("cargo {field}"), line_of(&cargo, field)?.into());
    }
    values.insert("rustfmt".into(), ask("cargo", &["fmt", "--version"])?);
    values.insert("clippy".into(), ask("cargo", &["clippy", "--version"])?);

    let folder = PathBuf::from(ask("rustc", &["--print", "sysroot"])?);
    for file in files(machine, &folder, host)? {
        let digest = machine.file_digest(&folder, &file)?;
        values.insert(format!("file {file}"), digest);
    }
    values.insert(
        "cfg".into(),
        ask("rustc", &["--print", "cfg", "--target", host])?,
    );
    let assembly = machine.output(
        "rustc",
        &[
            "-",
            "--crate-name",
            "probe",
            "--crate-type",
            "lib",
            "--edition",
            "2024",
            "--target",
            host,
            "-C",
            "opt-level=3",
            "-C",
            "codegen-units=1",
            "--emit",
            "asm",
            "-o",
            "-",
        ],
        PROGRAM.as_bytes(),
    )?;
    if assembly.is_empty() {
        return Err("rustc made no assembly of the small program".into());
    }
    values.insert("assembly".into(), machine.digest(&assembly)?);

    let settings = machine.output(
        "cargo",
        &[
            "-Zunstable-options",
            "config",
            "get",
            "--format",
            "json-value",
        ],
        &[],
    )?;
    let settings = json::parse(&settings, json::Limits::default())
        .map_err(|error| format!("Cargo's settings are not valid JSON: {error}"))?;
    add_settings("", &settings, &mut values);
    for (name, value) in machine.environment() {
        if variable_matters(&name) {
            values.insert(format!("variable {name}"), value);
        }
    }

    let id = machine.read(Path::new(MACHINE_ID)).map_err(|error| {
        format!("{error}; only Linux machines can be told apart by this command")
    })?;
    let id = std::str::from_utf8(&id).unwrap_or_default().trim();
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("{MACHINE_ID} does not hold a machine's number"));
    }
    let record = Record {
        machine: machine.digest(format!("{MACHINE_SALT}{id}").as_bytes())?,
        values,
    };
    record.check(commit, host)?;
    Ok(record)
}

/// Compares records from different machines and returns how many values each of them has.
pub fn agree(records: &[(String, Record)], commit: &str, host: &str) -> Result<usize, Vec<String>> {
    let [(first_name, first), others @ ..] = records else {
        return Err(vec!["there is no record to compare".into()]);
    };
    if others.is_empty() {
        return Err(vec!["one machine cannot agree with itself".into()]);
    }
    let mut problems = Vec::new();
    let mut seen = BTreeMap::new();
    for (name, record) in records {
        if let Err(problem) = record.check(commit, host) {
            problems.push(format!("{name}: {problem}"));
        }
        if let Some(earlier) = seen.insert(&record.machine, name) {
            problems.push(format!("{earlier} and {name} come from the same machine"));
        }
    }
    for (name, other) in others {
        let every: BTreeSet<_> = first.values.keys().chain(other.values.keys()).collect();
        for value in every {
            let (here, there) = (first.values.get(value), other.values.get(value));
            if here != there {
                problems.push(format!(
                    "`{value}` differs: {} in {first_name}, {} in {name}",
                    short(here),
                    short(there)
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(first.values.len())
    } else {
        Err(problems)
    }
}

/// The files that rustup installed for the parts of the compiler that a build uses.
fn files(machine: &impl Machine, folder: &Path, host: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    for part in [
        "rustc",
        "cargo",
        "rust-std",
        "rustfmt-preview",
        "clippy-preview",
    ] {
        let list = folder.join(format!("lib/rustlib/manifest-{part}-{host}"));
        let bytes = machine.read(&list).map_err(|error| {
            format!("the component {part} for {host} is not installed: {error}")
        })?;
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("the file list of {part} is not UTF-8 text"))?;
        let before = found.len();
        for line in text.lines() {
            let (kind, path) = line
                .split_once(':')
                .ok_or_else(|| format!("the file list of {part} has the odd line `{line}`"))?;
            // Manuals, licences and shell completions do not take part in a build.
            if path.starts_with("share/") || path.starts_with("etc/") {
                continue;
            }
            if kind != "file" {
                return Err(format!(
                    "the file list of {part} names `{line}`, which is not a single file"
                ));
            }
            found.insert(path.to_string());
        }
        if found.len() == before {
            return Err(format!("the file list of {part} names no file"));
        }
        if found.len() > MAX_FILES {
            return Err(format!(
                "the compiler has more than {MAX_FILES} files; is this rustup's list?"
            ));
        }
    }
    Ok(found)
}

/// Settings that decide where, how loudly or how fast Cargo works, but not what it builds. Everything
/// else is compared, so a setting that Cargo adds later is not overlooked.
const OTHER_SETTINGS: [&str; 13] = [
    "alias",
    "build.build-dir",
    "build.jobs",
    "build.target-dir",
    "cache",
    "cargo-new",
    "credential-alias",
    "future-incompat-report",
    "http",
    "net",
    "registries",
    "registry",
    "term",
];

fn add_settings(path: &str, setting: &Json, values: &mut BTreeMap<String, String>) {
    if OTHER_SETTINGS.contains(&path) {
        return;
    }
    if let Some(object) = setting.as_object() {
        for (name, inner) in object {
            let path = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            add_settings(&path, inner, values);
        }
    } else {
        let mut text = String::new();
        compact(&mut text, setting);
        values.insert(format!("setting {path}"), text);
    }
}

/// Can this environment variable change what Cargo builds?
fn variable_matters(name: &str) -> bool {
    const PLACES: [&str; 5] = [
        "CARGO_BUILD_BUILD_DIR",
        "CARGO_BUILD_JOBS",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_TARGET_DIR",
        "CARGO_TARGET_TMPDIR",
    ];
    const NAMES: [&str; 7] = [
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_INCREMENTAL",
        "RUSTC",
        "RUSTC_BOOTSTRAP",
        "RUSTC_WORKSPACE_WRAPPER",
        "RUSTC_WRAPPER",
        "RUSTFLAGS",
    ];
    const STARTS: [&str; 5] = [
        "CARGO_BUILD_",
        "CARGO_HOST_",
        "CARGO_PROFILE_",
        "CARGO_TARGET_",
        "CARGO_UNSTABLE_",
    ];
    !PLACES.contains(&name)
        && (NAMES.contains(&name) || STARTS.iter().any(|start| name.starts_with(start)))
}

/// The value of `name: value` in a version text, which must have it once.
fn line_of<'a>(text: &'a str, name: &str) -> Result<&'a str, String> {
    let mut found = text.lines().filter_map(|line| {
        line.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix(':'))
            .map(str::trim)
    });
    match (found.next(), found.next()) {
        (Some(value), None) if !value.is_empty() => Ok(value),
        _ => Err(format!(
            "the version text does not say `{name}` exactly once"
        )),
    }
}

fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn short(value: Option<&String>) -> String {
    match value {
        None => "missing".into(),
        Some(value) => {
            let line: String = value.chars().take(80).collect();
            let more = if line.len() < value.len() { "…" } else { "" };
            format!("{line:?}{more}")
        }
    }
}

fn compact(text: &mut String, value: &Json) {
    match value {
        Json::Null => text.push_str("null"),
        Json::Bool(value) => text.push_str(if *value { "true" } else { "false" }),
        Json::Number(number) => text.push_str(number.lexeme()),
        Json::String(value) => quote(text, value),
        Json::Array(items) => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                compact(text, item);
            }
            text.push(']');
        }
        Json::Object(object) => {
            text.push('{');
            for (index, (name, item)) in object.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                quote(text, name);
                text.push(':');
                compact(text, item);
            }
            text.push('}');
        }
    }
}

fn quote(text: &mut String, value: &str) {
    text.push('"');
    for character in value.chars() {
        match character {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\n' => text.push_str("\\n"),
            character if character < ' ' => {
                text.push_str(&format!("\\u{:04x}", u32::from(character)));
            }
            character => text.push(character),
        }
    }
    text.push('"');
}

#[cfg(test)]
#[path = "toolchain_agreement_tests.rs"]
mod tests;
