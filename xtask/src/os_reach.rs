//! What the code of the three local packages can reach outside itself.
//!
//! `registry/dependency_policy.json` lists the files that start programs, open
//! sockets, change files or read them. This check compares the lists with the code, so that
//! no new way out goes unnoticed. It begins at the targets that Cargo reports and
//! follows `mod` and `include!`, without what only tests compile. The internet is
//! refused everywhere, in tests too.
//!
//! It also refuses a Rust file that nothing compiles. Merges once dropped the `mod`
//! lines of six test files, and tests that never run look like tests that pass.
//!
//! It reads words, not meanings. A socket or file that is handed on is found where
//! it was opened. A macro that puts a name together from pieces is not seen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::json::{Json, Limits, parse};
use crate::registry_checks::RustToken::{self, Punctuation, Text, Word};
use crate::registry_checks::rust_tokens_with_text;
use crate::source_snapshot::repo_relative;

/// Whoever uses the internet through `std` has to write one of these.
const INTERNET: [&str; 5] = [
    "TcpListener",
    "TcpStream",
    "ToSocketAddrs",
    "UdpSocket",
    "to_socket_addrs",
];

/// `xtask/tests/independent_rights.rs` compiles this file itself.
const COMPILED_BY_A_TEST: &str = "xtask/tests/support/native_rights_fixture.rs";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reach {
    ChangesFiles,
    OpensSockets,
    StartsPrograms,
    /// The contents of a file, a folder or a link. Asking who owns a file, or whether
    /// it exists, is not on the list.
    ReadsFiles,
}

impl Reach {
    pub(crate) const ALL: [Self; 4] = [
        Self::ChangesFiles,
        Self::OpensSockets,
        Self::StartsPrograms,
        Self::ReadsFiles,
    ];

    /// The name of its list in the policy.
    pub(crate) const fn field(self) -> &'static str {
        match self {
            Self::ChangesFiles => "changes_files",
            Self::OpensSockets => "opens_sockets",
            Self::StartsPrograms => "starts_programs",
            Self::ReadsFiles => "reads_files",
        }
    }

    fn found_in(self, code: &[RustToken<'_>]) -> bool {
        match self {
            Self::ChangesFiles => {
                code.iter().any(|token| {
                    matches!(
                        token,
                        Word(
                            "OpenOptions"
                                | "DirBuilder"
                                | "set_permissions"
                                | "set_times"
                                | "set_modified"
                        )
                    )
                }) || renamed(code, "File")
                    || renamed(code, "fs")
                    || names(code, "File", |name| {
                        name.starts_with("create") || name == "options"
                    })
                    || names(code, "fs", |name| {
                        matches!(
                            name,
                            "write"
                                | "rename"
                                | "copy"
                                | "hard_link"
                                | "soft_link"
                                | "symlink"
                                | "chown"
                                | "fchown"
                                | "lchown"
                        ) || name.starts_with("create_dir")
                            || name.starts_with("remove_")
                    })
            }
            // A pair of sockets that a program makes for itself leads nowhere yet.
            Self::OpensSockets => ["UnixListener", "UnixStream", "UnixDatagram"]
                .into_iter()
                .any(|socket| {
                    renamed(code, socket)
                        || names(code, socket, |name| {
                            ["bind", "connect", "unbound"]
                                .iter()
                                .any(|start| name.starts_with(start))
                        })
                }),
            Self::StartsPrograms => {
                names(code, "process", |name| name == "Command")
                    || names(code, "Command", |name| name == "new")
            }
            Self::ReadsFiles => {
                code.iter()
                    .any(|token| matches!(token, Word("OpenOptions" | "read_dir" | "read_link")))
                    || renamed(code, "File")
                    || renamed(code, "fs")
                    || names(code, "File", |name| {
                        name.starts_with("open") || name == "options"
                    })
                    || names(code, "fs", |name| {
                        name.starts_with("read") || name == "copy"
                    })
            }
        }
    }
}

/// `parent::child`, `parent::{child, …}` or `parent::*`.
fn names(code: &[RustToken<'_>], parent: &str, child: impl Fn(&str) -> bool) -> bool {
    code.iter().enumerate().any(|(index, token)| {
        if !matches!(token, Word(word) if *word == parent) {
            return false;
        }
        let Some([Punctuation(':'), Punctuation(':'), rest @ ..]) = code.get(index + 1..) else {
            return false;
        };
        match rest {
            [Word(name), ..] => child(name),
            [Punctuation('*'), ..] => true,
            [Punctuation('{'), ..] => rest[..group_end(rest, 0)]
                .iter()
                .any(|token| matches!(token, Word(name) if child(name))),
            _ => false,
        }
    })
}

/// `use …::word as other` or `use …::word::{self as other}`. Under another name it
/// would not be found again. `<word as Trait>` renames nothing.
fn renamed(code: &[RustToken<'_>], word: &str) -> bool {
    code.windows(4).any(|part| {
        matches!(part, [before, Word(name), Word("as"), Word(other)]
            if *name == word && *other != "_" && !matches!(before, Punctuation('<' | '&')))
    }) || code.iter().enumerate().any(|(index, token)| {
        matches!(token, Word(name) if *name == word) && match code.get(index + 1..) {
            Some([Punctuation(':'), Punctuation(':'), rest @ ..])
                if matches!(rest.first(), Some(Punctuation('{'))) =>
            {
                rest[..group_end(rest, 0)].windows(3).any(
                    |part| matches!(part, [Word("self"), Word("as"), Word(other)] if *other != "_"),
                )
            }
            _ => false,
        }
    })
}

/// The place after the group that opens at `open`.
fn group_end(tokens: &[RustToken<'_>], open: usize) -> usize {
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        match token {
            Punctuation('(' | '[' | '{') => depth += 1,
            Punctuation(')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

/// The place after the attribute that begins at `index`, if one does.
fn attribute_end(tokens: &[RustToken<'_>], index: usize) -> Option<usize> {
    match tokens.get(index..)? {
        [Punctuation('#'), Punctuation('['), ..] => Some(group_end(tokens, index + 1)),
        [Punctuation('#'), Punctuation('!'), Punctuation('['), ..] => {
            Some(group_end(tokens, index + 2))
        }
        _ => None,
    }
}

/// `#[test]`, or a `#[cfg]` that never holds without tests.
fn only_in_tests(attribute: &[RustToken<'_>]) -> bool {
    match attribute {
        [_, _, Word("test"), _] => true,
        [
            _,
            _,
            Word("cfg"),
            Punctuation('('),
            condition @ ..,
            Punctuation(')'),
            _,
        ] => needs_tests(condition),
        _ => false,
    }
}

fn needs_tests(condition: &[RustToken<'_>]) -> bool {
    match condition {
        [Word("test")] => true,
        [Word("all"), Punctuation('('), inner @ .., Punctuation(')')] => {
            let mut depth = 0_usize;
            inner
                .split(|token| {
                    match token {
                        Punctuation('(') => depth += 1,
                        Punctuation(')') => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    depth == 0 && *token == Punctuation(',')
                })
                .any(needs_tests)
        }
        _ => false,
    }
}

/// The place after the item at `index`. Anything but an item, such as a field or a
/// match arm, is not skipped: rather one file too many on the list than one too few.
fn after_test_item(tokens: &[RustToken<'_>], mut index: usize) -> usize {
    while let Some(end) = attribute_end(tokens, index) {
        index = end;
    }
    let mut item = index;
    if tokens.get(item) == Some(&Word("pub")) {
        item += 1;
        if tokens.get(item) == Some(&Punctuation('(')) {
            item = group_end(tokens, item);
        }
    }
    if !matches!(
        tokens.get(item),
        Some(Word(
            "async"
                | "const"
                | "enum"
                | "fn"
                | "impl"
                | "let"
                | "macro_rules"
                | "mod"
                | "static"
                | "struct"
                | "trait"
                | "type"
                | "use"
        ))
    ) {
        return index;
    }
    let mut at = item;
    while let Some(token) = tokens.get(at) {
        match token {
            Punctuation(';') => return at + 1,
            Punctuation('{') => return group_end(tokens, at),
            Punctuation('(' | '[') => at = group_end(tokens, at),
            // The item ends with the block around it.
            Punctuation(')' | ']' | '}') => return at,
            _ => at += 1,
        }
    }
    at
}

/// `mod name;`. The modules of this file that are around it have a name or, with
/// `true`, a path of their own.
#[derive(Debug)]
struct Declared<'a> {
    inside: Vec<(&'a str, bool)>,
    name: &'a str,
    path: Option<&'a str>,
}

/// What one file contributes to a build.
#[derive(Debug, Default)]
struct Contribution<'a> {
    code: Vec<RustToken<'a>>,
    modules: Vec<Declared<'a>>,
    /// Rust code. With `true`, seen from the folder of the package.
    includes: Vec<(String, bool)>,
    /// Files whose bytes are compiled in, named in the same way.
    embeds: Vec<(String, bool)>,
}

impl<'a> Contribution<'a> {
    fn of(source: &'a str, tests: bool) -> Result<Self, String> {
        let tokens = rust_tokens_with_text(source);
        let mut found = Self::default();
        let mut inside: Vec<(&str, bool, usize)> = Vec::new();
        let mut depth = 0_usize;
        let mut path = None;
        let mut index = 0;
        while let Some(token) = tokens.get(index) {
            if let Some(end) = attribute_end(&tokens, index) {
                let attribute = &tokens[index..end];
                index = end;
                if !tests && only_in_tests(attribute) {
                    index = after_test_item(&tokens, end);
                    path = None;
                } else if let [_, _, Word("path"), Punctuation('='), Text(text), _] = attribute {
                    path = Some(*text);
                }
                continue;
            }
            match &tokens[index..] {
                [Word("mod"), Word(name), Punctuation(';'), ..] => {
                    let name = *name;
                    found.modules.push(Declared {
                        inside: inside
                            .iter()
                            .map(|(name, path, _)| (*name, *path))
                            .collect(),
                        name,
                        path: path.take(),
                    });
                    index += 3;
                    continue;
                }
                [Word("mod"), Word(name), Punctuation('{'), ..] => {
                    depth += 1;
                    inside.push(match path.take() {
                        Some(path) => (path, true, depth),
                        None => (*name, false, depth),
                    });
                    index += 3;
                    continue;
                }
                [Word("include"), Punctuation('!'), Punctuation(_), rest @ ..] => {
                    found.includes.push(included(rest)?);
                }
                [
                    Word("include_str" | "include_bytes"),
                    Punctuation('!'),
                    Punctuation(_),
                    rest @ ..,
                ] => found.embeds.push(included(rest)?),
                [Punctuation('{'), ..] => depth += 1,
                [Punctuation('}'), ..] => {
                    if inside.last().is_some_and(|(_, _, at)| *at == depth) {
                        inside.pop();
                    }
                    depth = depth.saturating_sub(1);
                }
                _ => {}
            }
            found.code.push(*token);
            index += 1;
        }
        Ok(found)
    }
}

/// The file in `include!("…")` or `include!(concat!(env!("CARGO_MANIFEST_DIR"), "/…"))`,
/// and in the same forms of `include_str!` and `include_bytes!`.
fn included(argument: &[RustToken<'_>]) -> Result<(String, bool), String> {
    match argument {
        [Text(file), Punctuation(_), ..] => Ok(((*file).to_owned(), false)),
        [
            Word("concat"),
            Punctuation('!'),
            Punctuation('('),
            Word("env"),
            Punctuation('!'),
            Punctuation('('),
            Text("CARGO_MANIFEST_DIR"),
            Punctuation(')'),
            Punctuation(','),
            Text(file),
            Punctuation(')' | ','),
            Punctuation(')'),
            ..,
        ] => Ok((file.trim_start_matches('/').to_owned(), true)),
        _ => Err("an include names its file in a way that this check cannot follow".into()),
    }
}

/// A file of the build. The modules of `lib.rs`, `mod.rs` and of a file with a
/// `#[path]` lie next to it, those of `other.rs` in the folder `other`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    file: String,
    beside: bool,
}

impl Place {
    fn folder(&self) -> &str {
        self.file.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    /// The folder of the package that this file belongs to.
    fn package(&self) -> String {
        let depth = if self.file.starts_with("crates/") {
            2
        } else {
            1
        };
        let parts: Vec<&str> = self.file.split('/').take(depth).collect();
        parts.join("/")
    }

    /// Where a file lies that this one includes.
    fn included(&self, (file, from_package): &(String, bool)) -> Result<String, String> {
        let folder = if *from_package {
            self.package()
        } else {
            self.folder().to_owned()
        };
        join(&folder, file).ok_or_else(|| format!("{}: cannot follow an include", self.file))
    }

    fn module(&self, declared: &Declared<'_>, files: &BTreeSet<&str>) -> Option<Self> {
        let mut folder = self.folder().to_owned();
        let by_path = declared
            .inside
            .first()
            .map_or(declared.path.is_some(), |(_, path)| *path);
        if !self.beside && !by_path {
            folder = self.file.strip_suffix(".rs")?.to_owned();
        }
        for (name, _) in &declared.inside {
            folder = join(&folder, name)?;
        }
        let candidates = match declared.path {
            Some(path) => vec![(join(&folder, path)?, true)],
            None => vec![
                (join(&folder, &format!("{}.rs", declared.name))?, false),
                (join(&folder, &format!("{}/mod.rs", declared.name))?, true),
            ],
        };
        candidates
            .into_iter()
            .find(|(file, _)| files.contains(file.as_str()))
            .map(|(file, beside)| Self { file, beside })
    }
}

/// `path` seen from `folder`, without `.` and `..`. Nothing above the workspace.
fn join(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" => return None,
            "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The files at which Cargo begins to compile the local packages, and whether it does
/// so without tests as well.
pub(crate) fn roots(metadata: &[u8]) -> Result<BTreeMap<String, bool>, String> {
    let document = parse(metadata, Limits::default())
        .map_err(|error| format!("Metadata parse failed: {error}"))?;
    let list = |value: &Json, name: &str| -> Result<Vec<Json>, String> {
        value
            .get(name)
            .and_then(Json::as_array)
            .map(<[Json]>::to_vec)
            .ok_or_else(|| format!("Metadata has no list `{name}`"))
    };
    let root = document
        .get("workspace_root")
        .and_then(Json::as_str)
        .ok_or("Metadata workspace root missing")?;
    let mut roots = BTreeMap::new();
    for package in list(&document, "packages")? {
        if package
            .get("source")
            .is_some_and(|source| source.as_str().is_some())
        {
            continue;
        }
        for target in list(&package, "targets")? {
            let program = list(&target, "kind")?
                .iter()
                .any(|kind| !matches!(kind.as_str(), Some("test" | "bench")));
            let source = target
                .get("src_path")
                .and_then(Json::as_str)
                .ok_or("Target source path missing")?;
            let file = repo_relative(Path::new(source), Path::new(root))
                .ok_or_else(|| format!("Target source is outside the workspace: {source}"))?;
            roots.insert(file, program);
        }
    }
    Ok(roots)
}

/// Follows the modules from `roots` in a build with or without tests, and shows each
/// file that belongs to it to `visit`, with the files whose bytes it compiles in.
fn follow<'a, 'r>(
    roots: impl Iterator<Item = &'r String>,
    tests: bool,
    sources: &'a BTreeMap<&'a str, String>,
    mut visit: impl FnMut(&'a str, &[RustToken<'_>], Vec<String>),
) -> Result<(), String> {
    let files: BTreeSet<&str> = sources.keys().copied().collect();
    let mut waiting: Vec<Place> = roots
        .map(|file| Place {
            file: file.clone(),
            beside: true,
        })
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(place) = waiting.pop() {
        if !seen.insert(place.clone()) {
            continue;
        }
        let (file, source) = sources
            .get_key_value(place.file.as_str())
            .ok_or_else(|| format!("{} is not a reviewed Rust file", place.file))?;
        let found = Contribution::of(source, tests).map_err(|error| format!("{file}: {error}"))?;
        let embeds: Result<Vec<String>, String> = found
            .embeds
            .iter()
            .map(|embed| place.included(embed))
            .collect();
        visit(file, &found.code, embeds?);
        for declared in &found.modules {
            waiting.push(place.module(declared, &files).ok_or_else(|| {
                format!("{file}: cannot find the file of `mod {}`", declared.name)
            })?);
        }
        for include in &found.includes {
            waiting.push(Place {
                file: place.included(include)?,
                beside: true,
            });
        }
    }
    Ok(())
}

/// The lists of all local packages together. Their form is already checked.
fn listed(policy: &Json) -> Result<BTreeMap<Reach, BTreeSet<&str>>, String> {
    let rows = policy
        .get("admission")
        .and_then(|admission| admission.get("local_packages"))
        .and_then(Json::as_array)
        .ok_or("The policy has no local packages")?;
    let mut lists: BTreeMap<Reach, BTreeSet<&str>> = BTreeMap::new();
    for row in rows {
        for reach in Reach::ALL {
            let list = row
                .get("runtime_closure")
                .and_then(|runtime| runtime.get(reach.field()))
                .and_then(Json::as_array)
                .ok_or_else(|| format!("A local package has no list `{}`", reach.field()))?;
            lists
                .entry(reach)
                .or_default()
                .extend(list.iter().filter_map(Json::as_str));
        }
    }
    Ok(lists)
}

/// Every Rust file that a build with tests compiles, and every other file whose bytes
/// it compiles in, each with one Rust file that does so.
pub(crate) fn compiled<'a>(
    roots: &BTreeMap<String, bool>,
    sources: &'a BTreeMap<&'a str, String>,
) -> Result<(BTreeSet<&'a str>, BTreeMap<String, &'a str>), String> {
    let mut rust = BTreeSet::from([COMPILED_BY_A_TEST]);
    let mut embedded = BTreeMap::new();
    follow(roots.keys(), true, sources, |file, _, embeds| {
        rust.insert(file);
        embedded.extend(embeds.into_iter().map(|embed| (embed, file)));
    })?;
    Ok((rust, embedded))
}

/// Compares the policy with the code. `sources` holds every reviewed Rust file, and
/// `reviewed` names every file of the snapshot.
pub(crate) fn check(
    policy: &Json,
    roots: &BTreeMap<String, bool>,
    sources: &BTreeMap<&str, String>,
    reviewed: &BTreeSet<&str>,
) -> Result<String, String> {
    let mut problems = Vec::new();
    for (file, source) in sources {
        for token in rust_tokens_with_text(source) {
            if let Word(word) = token
                && INTERNET.contains(&word)
            {
                problems.push(format!("{file} uses the internet: `{word}`"));
                break;
            }
        }
    }
    let (rust, embedded) = compiled(roots, sources)?;
    for file in sources.keys().filter(|file| !rust.contains(*file)) {
        problems.push(format!("nothing compiles {file}, so no test in it runs"));
    }
    for (embed, file) in &embedded {
        if !reviewed.contains(embed.as_str()) {
            problems.push(format!(
                "{file} compiles in {embed}, which the reviewed snapshot does not name"
            ));
        }
    }
    let programs = roots.iter().filter(|(_, program)| **program);
    let mut found: BTreeMap<Reach, BTreeSet<&str>> = BTreeMap::new();
    follow(
        programs.map(|(file, _)| file),
        false,
        sources,
        |file, code, _| {
            for reach in Reach::ALL {
                if reach.found_in(code) {
                    found.entry(reach).or_default().insert(file);
                }
            }
        },
    )?;
    let listed = listed(policy)?;
    let nothing = BTreeSet::new();
    let mut counts = Vec::new();
    for reach in Reach::ALL {
        let name = reach.field();
        let found = found.get(&reach).unwrap_or(&nothing);
        let listed = listed.get(&reach).unwrap_or(&nothing);
        for file in found.difference(listed) {
            problems.push(format!("{file} belongs on the list `{name}`"));
        }
        for file in listed.difference(found) {
            problems.push(format!(
                "{file} is on the list `{name}`, but the code does not show it"
            ));
        }
        counts.push(format!("{name} {}", found.len()));
    }
    if problems.is_empty() {
        Ok(format!(
            "{} Rust files, all of them compiled and none with internet; {} other files compiled in, all reviewed; outside tests {}",
            sources.len(),
            embedded.len(),
            counts.join(", ")
        ))
    } else {
        Err(format!(
            "The code does not match registry/dependency_policy.json: {}",
            problems.join("; ")
        ))
    }
}
