use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use crate::json::{Json, Limits, parse};
use crate::os_reach::{Reach, check, compiled, roots};
use crate::source_snapshot;

const LINUX: &str = "x86_64-unknown-linux-gnu";

/// A policy with one package and these three lists. It lets nothing read.
fn policy(changes: &[&str], sockets: &[&str], programs: &[&str]) -> Json {
    policy_with_readers(changes, sockets, programs, &[])
}

fn policy_with_readers(
    changes: &[&str],
    sockets: &[&str],
    programs: &[&str],
    readers: &[&str],
) -> Json {
    let text = format!(
        r#"{{"admission":{{"local_packages":[{{"runtime_closure":{{"changes_files":{changes:?},"opens_sockets":{sockets:?},"starts_programs":{programs:?},"reads_files":{readers:?}}}}}]}}}}"#
    );
    parse(text.as_bytes(), Limits::default()).unwrap()
}

/// Checks a tree that begins at `src/lib.rs`.
fn tree(policy: &Json, files: &[(&'static str, &str)]) -> Result<String, String> {
    tree_with(policy, files, &[])
}

/// The same with files in the snapshot that are not Rust.
fn tree_with(
    policy: &Json,
    files: &[(&'static str, &str)],
    data: &[&'static str],
) -> Result<String, String> {
    let sources: BTreeMap<&str, String> = files
        .iter()
        .map(|(file, source)| (*file, (*source).to_owned()))
        .collect();
    let reviewed = sources.keys().chain(data).copied().collect();
    check(
        policy,
        &BTreeMap::from([("src/lib.rs".to_owned(), true)]),
        &sources,
        &reviewed,
    )
}

/// What a single file reaches, read from the refusals of an empty policy.
fn alone(source: &str) -> Vec<Reach> {
    let refusal = tree(&policy(&[], &[], &[]), &[("src/lib.rs", source)]).err();
    Reach::ALL
        .into_iter()
        .filter(|reach| {
            refusal
                .as_ref()
                .is_some_and(|text| text.contains(&format!("list `{}`", reach.field())))
        })
        .collect()
}

#[test]
fn every_way_to_write_it_is_found_and_similar_words_are_not() {
    use Reach::{ChangesFiles, OpensSockets, ReadsFiles, StartsPrograms};
    for (source, expected) in [
        (
            "fn f() { std::process::Command::new(p); }",
            vec![StartsPrograms],
        ),
        ("use std::process::Command as Os;", vec![StartsPrograms]),
        (
            "use std::process::{Child, Command as Os};",
            vec![StartsPrograms],
        ),
        (
            "use std::{fmt, process::{Child, Command}};",
            vec![StartsPrograms],
        ),
        ("use std::process::*;", vec![StartsPrograms]),
        ("fn f() { std::process::id(); process::exit(1) }", vec![]),
        ("use crate::wire::Command; fn f(c: Command) {}", vec![]),
        ("fn f() { UnixListener::bind(p); }", vec![OpensSockets]),
        ("fn f() { UnixStream::connect(p); }", vec![OpensSockets]),
        ("fn f() { UnixDatagram::unbound(); }", vec![OpensSockets]),
        (
            "use std::os::unix::net::UnixStream as S;",
            vec![OpensSockets],
        ),
        (
            "fn f(s: &UnixStream) { UnixStream::pair(); <UnixStream as Read>::read(s) }",
            vec![],
        ),
        ("fn f() { fs::write(p, b); }", vec![ChangesFiles]),
        ("fn f() { std::fs::remove_dir_all(p); }", vec![ChangesFiles]),
        ("use std::fs::{self, rename};", vec![ChangesFiles]),
        // Under another name, or with a choice made elsewhere, it may be both.
        ("use std::fs as files;", vec![ChangesFiles, ReadsFiles]),
        (
            "use std::fs::{self as files};",
            vec![ChangesFiles, ReadsFiles],
        ),
        (
            "use std::{io, fs::{DirEntry, self as files}};",
            vec![ChangesFiles, ReadsFiles],
        ),
        ("use std::{fs::{self}, io::{self as streams}};", vec![]),
        ("use std::fs::*;", vec![ChangesFiles, ReadsFiles]),
        ("use std::fs::File as F;", vec![ChangesFiles, ReadsFiles]),
        ("use std::os::unix::fs::symlink;", vec![ChangesFiles]),
        ("fn f() { File::create(p); }", vec![ChangesFiles]),
        (
            "fn f() { File::options(); }",
            vec![ChangesFiles, ReadsFiles],
        ),
        (
            "fn f() { OpenOptions::new(); }",
            vec![ChangesFiles, ReadsFiles],
        ),
        (
            "fn f(file: &File) { file.set_permissions(m); }",
            vec![ChangesFiles],
        ),
        ("fn f() { fs::read(p); }", vec![ReadsFiles]),
        ("fn f() { File::open(p); }", vec![ReadsFiles]),
        ("use std::fs::{self, read_to_string};", vec![ReadsFiles]),
        (
            "fn f(folder: &Path) { folder.read_dir(); }",
            vec![ReadsFiles],
        ),
        ("fn f(link: &Path) { link.read_link(); }", vec![ReadsFiles]),
        // Its owner and its size say nothing about what is in it, and whoever is handed
        // an open file did not choose it.
        (
            "fn f() { fs::symlink_metadata(p); p.exists(); <File as Read>::read(f); f.read(b) }",
            vec![],
        ),
        (
            "fn f() { fs::copy(a, b); UnixStream::connect(p); Command::new(p); }",
            vec![ChangesFiles, OpensSockets, StartsPrograms, ReadsFiles],
        ),
        // Words in comments and texts do nothing.
        (
            "// Command::new\nfn f() { \"fs::write(p, b)\"; r#\"Command::new\"#; }",
            vec![],
        ),
    ] {
        assert_eq!(alone(source), expected, "{source}");
    }
}

#[test]
fn only_items_for_tests_are_left_out() {
    let start = "std::process::Command::new(p)";
    for (source, counts) in [
        (
            format!("#[cfg(test)] mod tests {{ fn f() {{ {start} }} }}"),
            false,
        ),
        (
            format!("#[cfg(all(test, unix))] fn f() {{ {start} }}"),
            false,
        ),
        (
            format!("#[cfg(all(unix, all(test)))] pub(crate) fn f() {{ {start} }}"),
            false,
        ),
        (
            format!("#[test]\n#[ignore = \"slow\"]\nfn f() {{ {start} }}"),
            false,
        ),
        (
            format!("#[cfg(test)] pub(in crate::a) mod t {{ fn f() {{ {start} }} }}"),
            false,
        ),
        ("#[cfg(test)] use std::process::Command;".into(), false),
        (
            "#[cfg(test)] const A: [u8; 2] = [0; 2]; fn f() {}".into(),
            false,
        ),
        // The item after it belongs to the program again.
        (format!("#[cfg(test)] use a::b; fn f() {{ {start} }}"), true),
        (
            format!("#[cfg(test)] fn g(a: [u8; 2]) {{}} fn f() {{ {start} }}"),
            true,
        ),
        (
            format!("#[cfg(test)] const A: [u8; 2] = [0; 2]; fn f() {{ {start} }}"),
            true,
        ),
        // These hold in a build without tests, or may hold in one.
        (format!("#[cfg(not(test))] fn f() {{ {start} }}"), true),
        (
            format!("#[cfg(any(test, unix))] fn f() {{ {start} }}"),
            true,
        ),
        (
            format!("#[cfg(all(unix, not(test)))] fn f() {{ {start} }}"),
            true,
        ),
        (
            format!("#[cfg(feature = \"test\")] fn f() {{ {start} }}"),
            true,
        ),
        // A field or an arm ends where no item would, so nothing after it is skipped.
        (
            format!("fn f() {{ match a {{ #[cfg(test)] A => 1, B => {start} }} }}"),
            true,
        ),
        (
            format!("fn f() {{ S {{ #[cfg(test)] a: 1, b: {start} }} }}"),
            true,
        ),
    ] {
        let expected: &[Reach] = if counts {
            &[Reach::StartsPrograms]
        } else {
            &[]
        };
        assert_eq!(alone(&source), expected, "{source}");
    }
}

#[test]
fn modules_are_found_where_the_compiler_looks_for_them() {
    let start = "fn f() { std::process::Command::new(p); }";
    for (label, files, reached) in [
        (
            "beside the root",
            vec![("src/lib.rs", "mod a;"), ("src/a.rs", start)],
            "src/a.rs",
        ),
        (
            "in the folder of its parent, not beside it",
            vec![
                ("src/lib.rs", "pub mod a; mod b;"),
                ("src/a.rs", "pub(crate) mod b;"),
                ("src/a/b.rs", start),
                ("src/b.rs", ""),
            ],
            "src/a/b.rs",
        ),
        (
            "beside mod.rs",
            vec![
                ("src/lib.rs", "mod a;"),
                ("src/a/mod.rs", "mod b;"),
                ("src/a/b.rs", start),
            ],
            "src/a/b.rs",
        ),
        (
            "in the folder of a module with a body",
            vec![
                ("src/lib.rs", "mod a;"),
                ("src/a.rs", "mod x { fn g() {} mod y { mod b; } } mod c;"),
                ("src/a/x/y/b.rs", start),
                ("src/a/c.rs", ""),
            ],
            "src/a/x/y/b.rs",
        ),
        (
            "at its own path, with its modules beside it",
            vec![
                ("src/lib.rs", "mod a;"),
                ("src/a.rs", "#[path = \"../other/z.rs\"] mod b;"),
                ("other/z.rs", "mod c;"),
                ("other/c.rs", start),
            ],
            "other/c.rs",
        ),
        (
            "in an included file",
            vec![
                ("src/lib.rs", "include!(\"core.rs\");"),
                ("src/core.rs", "mod a;"),
                ("src/a.rs", start),
            ],
            "src/a.rs",
        ),
    ] {
        assert_eq!(
            tree(&policy(&[], &[], &[reached]), &files),
            Ok(format!(
                "{} Rust files, all of them compiled and none with internet; 0 other files compiled in, all reviewed; outside tests changes_files 0, opens_sockets 0, starts_programs 1, reads_files 0",
                files.len()
            )),
            "{label}"
        );
        let refusal = tree(&policy(&[], &[], &[]), &files).unwrap_err();
        assert!(
            refusal.ends_with(&format!("{reached} belongs on the list `starts_programs`")),
            "{label}: {refusal}"
        );
    }

    // Only tests compile it, so no list names it.
    let nothing = policy(&[], &[], &[]);
    let files = [
        (
            "src/lib.rs",
            "#[cfg(test)]\n#[path = \"faults.rs\"]\nmod tests;",
        ),
        ("src/faults.rs", start),
    ];
    assert!(tree(&nothing, &files).is_ok());
    for (source, cause) in [
        ("mod lost;", "cannot find the file of `mod lost`"),
        ("include!(concat!(\"a\", \"b\"));", "cannot follow"),
        (
            "include!(\"lost.rs\");",
            "src/lost.rs is not a reviewed Rust file",
        ),
        ("#[path = \"../../a.rs\"] mod a;", "cannot find the file"),
    ] {
        let refusal = tree(&nothing, &[("src/lib.rs", source)]).unwrap_err();
        assert!(refusal.contains(cause), "{source}: {refusal}");
    }
}

#[test]
fn a_file_that_is_compiled_in_must_be_a_reviewed_one() {
    let nothing = policy(&[], &[], &[]);
    let beside = "const A: &str = include_str!(\"data/a.json\");";
    let above =
        "#[cfg(test)]\nmod tests { const A: &[u8] = include_bytes!(\"../shared/a.json\"); }";
    let package =
        "const A: &[u8] = include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/a.json\"));";
    for (source, data) in [
        (beside, "src/data/a.json"),
        // What only a test compiles in is part of what the official check judges, too.
        (above, "shared/a.json"),
        (package, "src/a.json"),
    ] {
        let files = [("src/lib.rs", source)];
        let passed = tree_with(&nothing, &files, &[data]).expect(source);
        assert!(passed.contains("; 1 other files compiled in, all reviewed;"));
        let refusal = tree_with(&nothing, &files, &["a.json", "src/b.json"]).unwrap_err();
        assert!(
            refusal.ends_with(&format!(
                "src/lib.rs compiles in {data}, which the reviewed snapshot does not name"
            )),
            "{refusal}"
        );
    }
    for source in [
        "const A: &str = include_str!(concat!(\"a\", \".json\"));",
        "const A: &str = include_str!(\"../../a.json\");",
    ] {
        let refusal = tree_with(&nothing, &[("src/lib.rs", source)], &["a.json"]).unwrap_err();
        assert!(refusal.contains("cannot follow"), "{refusal}");
    }
    // A comment and a text compile nothing in.
    let words = "// include_str!(\"a\")\nconst A: &str = \"include_bytes!(\\\"a\\\")\";";
    let passed = tree(&nothing, &[("src/lib.rs", words)]).unwrap();
    assert!(passed.contains("; 0 other files compiled in"));
}

#[test]
fn a_list_must_name_every_file_and_no_other() {
    let files = [("src/lib.rs", "fn f() { fs::write(p, b); }")];
    assert!(tree(&policy(&["src/lib.rs"], &[], &[]), &files).is_ok());
    let refusal = tree(&policy(&["src/lib.rs"], &["src/lib.rs"], &[]), &files).unwrap_err();
    assert!(
        refusal
            .ends_with("src/lib.rs is on the list `opens_sockets`, but the code does not show it")
    );

    // The same file may not read as well without being named for that too.
    let files = [("src/lib.rs", "fn f() { fs::write(p, fs::read(q)); }")];
    let both = policy_with_readers(&["src/lib.rs"], &[], &[], &["src/lib.rs"]);
    assert!(tree(&both, &files).is_ok());
    let refusal = tree(&policy(&["src/lib.rs"], &[], &[]), &files).unwrap_err();
    assert!(refusal.ends_with("src/lib.rs belongs on the list `reads_files`"));
}

#[test]
fn a_file_that_nothing_compiles_is_refused() {
    let nothing = policy(&[], &[], &[]);
    let package = |lib: &str, test: &str| {
        let sources = BTreeMap::from([
            ("crates/a/src/lib.rs", lib.to_owned()),
            ("crates/a/src/deep/tests.rs", "#[test] fn t() {}".to_owned()),
            ("crates/a/tests/t.rs", test.to_owned()),
            ("crates/a/shared/fixture.rs", String::new()),
        ]);
        let roots = BTreeMap::from([
            ("crates/a/src/lib.rs".to_owned(), true),
            ("crates/a/tests/t.rs".to_owned(), false),
        ]);
        check(&nothing, &roots, &sources, &BTreeSet::new())
    };
    let lib = "#[cfg(test)]\n#[path = \"deep\"]\nmod tests_of_deep { mod tests; }";
    let test = "include!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/shared/fixture.rs\"));";
    assert!(package(lib, test).is_ok());
    for (lib, test, lost) in [
        ("", test, "crates/a/src/deep/tests.rs"),
        ("// mod tests;", test, "crates/a/src/deep/tests.rs"),
        (lib, "", "crates/a/shared/fixture.rs"),
    ] {
        let refusal = package(lib, test).unwrap_err();
        assert!(
            refusal.ends_with(&format!("nothing compiles {lost}, so no test in it runs")),
            "{refusal}"
        );
    }
}

/// The policy, where Cargo begins, the Rust files and all files of the snapshot.
type Workspace = (
    Json,
    BTreeMap<String, bool>,
    BTreeMap<String, String>,
    BTreeSet<String>,
);

fn real() -> Workspace {
    let root = crate::workspace_root().expect("actual invocation workspace");
    let read = |file: &str| fs::read(root.join(file)).expect("a file of the workspace");
    let policy = parse(&read("registry/dependency_policy.json"), Limits::default()).unwrap();
    let snapshot = source_snapshot::parse_manifest(
        &read("registry/source_snapshot.json"),
        source_snapshot::Limits::default(),
    )
    .unwrap();
    crate::fetch_packages(&root).expect("the approved packages are in Cargo's local store");
    let metadata = crate::collect_metadata(&root, LINUX).expect("real Cargo metadata");
    let sources = crate::rust_sources(&root, &snapshot).unwrap();
    let sources = sources
        .into_iter()
        .map(|(file, source)| (file.to_owned(), source))
        .collect();
    let reviewed = snapshot.files().map(str::to_owned).collect();
    (policy, roots(&metadata).unwrap(), sources, reviewed)
}

#[test]
fn the_real_code_matches_the_real_policy_and_one_change_does_not() {
    const LIBRARY: &str = "crates/fa-reference/src/round.rs";
    let (policy, roots, sources, reviewed) = real();
    let reviewed: BTreeSet<&str> = reviewed.iter().map(String::as_str).collect();
    let verdict = |file: &str, added: &str| {
        let mut sources: BTreeMap<&str, String> = sources
            .iter()
            .map(|(file, source)| (file.as_str(), source.clone()))
            .collect();
        sources.get_mut(file).expect("a real file").push_str(added);
        check(&policy, &roots, &sources, &reviewed)
    };
    let programs = roots.values().filter(|program| **program).count();
    assert_eq!(programs, 26, "{roots:?}");
    let summary = verdict(LIBRARY, "").expect("the policy names what the code reaches");
    assert!(
        summary.ends_with("changes_files 30, opens_sockets 15, starts_programs 7, reads_files 55"),
        "{summary}"
    );

    let start = "\nfn f() { std::process::Command::new(\"sh\"); }";
    let refusal = verdict(LIBRARY, start).unwrap_err();
    assert!(refusal.ends_with(&format!("{LIBRARY} belongs on the list `starts_programs`")));
    let refusal = verdict(LIBRARY, "\nfn f() { std::fs::read(\"key\"); }").unwrap_err();
    assert!(refusal.ends_with(&format!("{LIBRARY} belongs on the list `reads_files`")));
    let hidden = format!("\n#[cfg(test)]\nmod more_tests {{{start} }}");
    assert!(verdict(LIBRARY, &hidden).is_ok());

    // A merge that drops the registration of this very file does not go unnoticed.
    let mut unregistered: BTreeMap<&str, String> = sources
        .iter()
        .map(|(file, source)| (file.as_str(), source.clone()))
        .collect();
    let main = unregistered.get_mut("xtask/src/main.rs").unwrap();
    *main = main.replace("mod os_reach_tests;", "mod json_tests;");
    let refusal = check(&policy, &roots, &unregistered, &reviewed).unwrap_err();
    assert!(
        refusal.ends_with("nothing compiles xtask/src/os_reach_tests.rs, so no test in it runs")
    );

    // Each file that lies outside the scanned folders is named because code compiles it
    // in. Without one of them in the snapshot, the same code is refused.
    let borrowed: BTreeMap<&str, String> = sources
        .iter()
        .map(|(file, source)| (file.as_str(), source.clone()))
        .collect();
    let (_, embedded) = compiled(&roots, &borrowed).unwrap();
    let outside = source_snapshot::EMBEDDED_INPUTS;
    let mut fewer = reviewed.clone();
    for named in outside {
        assert!(embedded.contains_key(named), "no code compiles in {named}");
        assert!(fewer.remove(named), "{named} is not in the snapshot");
    }
    let refusal = check(&policy, &roots, &borrowed, &fewer).unwrap_err();
    let refused = "which the reviewed snapshot does not name";
    assert_eq!(refusal.matches(refused).count(), outside.len(), "{refusal}");
    for named in outside {
        let line = format!("{} compiles in {named}, {refused}", embedded[named]);
        assert!(refusal.contains(&line), "{refusal}");
    }

    // The internet is refused in tests as well, and so is a name lookup.
    for (file, added) in [
        (LIBRARY, "\nuse std::net::TcpStream as S;"),
        (
            "crates/fa-reference/tests/actor_process.rs",
            "\nfn f() { UdpSocket::bind(a); }",
        ),
        (
            "crates/fa-journal/src/file.rs",
            "\nfn f() { \"a:80\".to_socket_addrs(); }",
        ),
    ] {
        let refusal = verdict(file, added).unwrap_err();
        assert!(
            refusal.contains(&format!("{file} uses the internet")),
            "{refusal}"
        );
    }
}
