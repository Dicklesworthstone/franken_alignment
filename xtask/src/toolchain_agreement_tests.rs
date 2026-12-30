use super::*;

const COMMIT: &str = "cea272fa356e94bd2ee2cadf376630aa0683867a";
const HOST: &str = "x86_64-unknown-linux-gnu";
const CONFIG: &str = "cargo -Zunstable-options config get --format json-value";
const CLIPPY_FILES: &str = "lib/rustlib/manifest-clippy-preview-x86_64-unknown-linux-gnu";
const LIBRARY: &str = "lib/rustlib/x86_64-unknown-linux-gnu/lib/libstd-9b1c.rlib";

/// What must happen, and the change of a machine that causes it.
type Case = (&'static str, fn(&mut Fake));

/// A machine whose programs, files and variables a test can change one by one.
struct Fake {
    folder: &'static str,
    answers: BTreeMap<String, String>,
    files: BTreeMap<PathBuf, String>,
    variables: Vec<(String, String)>,
}

/// Not a real hash: 64 digits in which every byte counts are enough to tell texts apart.
fn digits(bytes: &[u8]) -> String {
    let mut text = String::new();
    for seed in 0..4_u64 {
        let mut state = 0xcbf2_9ce4_8422_2325 ^ seed;
        for byte in bytes {
            state = (state ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        text.push_str(&format!("{state:016x}"));
    }
    text
}

impl Machine for Fake {
    fn output(&self, program: &str, arguments: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        let mut line = format!("{program} {}", arguments.join(" "));
        if arguments.first() == Some(&"-") {
            assert_eq!(input, PROGRAM.as_bytes());
            line = "assembly".into();
        }
        self.answers
            .get(&line)
            .map(|answer| answer.clone().into_bytes())
            .ok_or_else(|| format!("{line} failed"))
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        self.files
            .get(path)
            .map(|text| text.clone().into_bytes())
            .ok_or_else(|| format!("Cannot read {}", path.display()))
    }

    fn file_digest(&self, folder: &Path, relative: &str) -> Result<String, String> {
        Ok(digits(&self.read(&folder.join(relative))?))
    }

    fn digest(&self, bytes: &[u8]) -> Result<String, String> {
        Ok(digits(bytes))
    }

    fn environment(&self) -> Vec<(String, String)> {
        self.variables.clone()
    }
}

impl Fake {
    fn new(folder: &'static str, id: char) -> Self {
        let mut machine = Self {
            folder,
            answers: BTreeMap::new(),
            files: BTreeMap::new(),
            variables: Vec::new(),
        };
        for (question, answer) in [
            (
                "rustc -Vv",
                "rustc 1.100.0-nightly (cea272fa3 2026-09-07)\nbinary: rustc\ncommit-hash: cea272fa356e94bd2ee2cadf376630aa0683867a\ncommit-date: 2026-09-07\nhost: x86_64-unknown-linux-gnu\nrelease: 1.100.0-nightly\nLLVM version: 23.1.1\n",
            ),
            (
                "cargo -Vv",
                "cargo 1.100.0-nightly (3c0b53475 2026-09-04)\nrelease: 1.100.0-nightly\ncommit-hash: 3c0b534756e166d12eb9fd2e1abfe5b42ac6101e\ncommit-date: 2026-09-04\nhost: x86_64-unknown-linux-gnu\nos: Ubuntu 24.4.0 [64-bit]\n",
            ),
            (
                "cargo fmt --version",
                "rustfmt 1.10.0-nightly (cea272fa35 2026-09-07)\n",
            ),
            (
                "cargo clippy --version",
                "clippy 0.1.100 (cea272fa35 2026-09-07)\n",
            ),
            ("rustc --print sysroot", folder),
            (
                "rustc --print cfg --target x86_64-unknown-linux-gnu",
                "panic=\"unwind\"\ntarget_feature=\"sse2\"\n",
            ),
            ("assembly", "weigh:\n\tmulps\t%xmm1, %xmm0\n"),
            (
                CONFIG,
                r#"{"env":{"TMPDIR":{"force":true,"value":"/tmp"}}}"#,
            ),
        ] {
            machine.answers.insert(question.into(), answer.into());
        }
        for (part, list) in [
            (
                "rustc",
                vec![
                    "bin/rustc",
                    "lib/librustc_driver-74f1.so",
                    "share/man/rustc.1",
                ],
            ),
            ("cargo", vec!["bin/cargo", "etc/bash_completion.d/cargo"]),
            (
                "rust-std",
                vec!["lib/rustlib/x86_64-unknown-linux-gnu/lib/libstd-9b1c.rlib"],
            ),
            ("rustfmt-preview", vec!["bin/cargo-fmt", "bin/rustfmt"]),
            (
                "clippy-preview",
                vec!["bin/cargo-clippy", "bin/clippy-driver"],
            ),
        ] {
            let lines: String = list.iter().map(|file| format!("file:{file}\n")).collect();
            machine.put(&format!("lib/rustlib/manifest-{part}-{HOST}"), &lines);
            for file in list {
                machine.put(file, &format!("the bytes of {file}"));
            }
        }
        machine.files.insert(
            MACHINE_ID.into(),
            format!("{}\n", id.to_string().repeat(32)),
        );
        machine
    }

    fn put(&mut self, file: &str, text: &str) {
        self.files
            .insert(Path::new(self.folder).join(file), text.into());
    }

    fn answer(&mut self, question: &str, old: &str, new: &str) {
        let answer = self.answers.get_mut(question).unwrap();
        assert!(answer.contains(old), "{question} does not contain {old}");
        *answer = answer.replace(old, new);
    }

    fn record(&self) -> Result<Record, String> {
        record(self, COMMIT, HOST)
    }
}

fn pair() -> (Fake, Fake) {
    (
        Fake::new("/home/one/toolchain", 'a'),
        Fake::new("/opt/two", 'b'),
    )
}

/// Both records go through a log, as they do in use.
fn compare(one: &Record, two: &Record) -> Result<usize, Vec<String>> {
    let logged = |record: &Record| {
        let log = format!("EXECUTE rustc -Vv\n{}\nREMOTE EXIT 0\n", record.render());
        let found = Record::find(log.as_bytes()).unwrap();
        assert_eq!(&found, record);
        found
    };
    agree(
        &[("one".into(), logged(one)), ("two".into(), logged(two))],
        COMMIT,
        HOST,
    )
}

#[test]
fn two_machines_agree_when_only_their_places_and_speeds_differ() {
    let (one, mut two) = pair();
    two.answer("cargo -Vv", "os: Ubuntu 24.4.0", "os: Debian 13.0.0");
    two.answer(
        CONFIG,
        r#"{"env""#,
        r#"{"alias":{"t":"test"},"build":{"jobs":2,"target-dir":"/big"},"net":{"retry":9},"env""#,
    );
    two.put("share/man/rustc.1", "another edition of the manual");
    two.put("bin/rust-analyzer", "a component that no build uses");
    for (name, value) in [
        ("CARGO_BUILD_JOBS", "2"),
        ("CARGO_TARGET_DIR", "/big"),
        ("HOME", "/root"),
    ] {
        two.variables.push((name.into(), value.into()));
    }
    let (one, two) = (one.record().unwrap(), two.record().unwrap());
    assert_ne!(one.machine, two.machine);
    // Nine about versions and results, two settings, and the eight files that take part in a build.
    assert_eq!(one.values.len(), 9 + 2 + 8, "{:#?}", one.values);
    assert_eq!(compare(&one, &two), Ok(one.values.len()));
}

#[test]
fn every_difference_that_can_change_a_build_is_named_and_nothing_else() {
    let cases: &[Case] = &[
        // The version text stays right; only the bytes tell.
        ("file bin/cargo", |machine| {
            machine.put("bin/cargo", "#!/bin/sh\nexec cargo-real \"$@\"\n")
        }),
        (
            "file lib/rustlib/x86_64-unknown-linux-gnu/lib/libstd-9b1c.rlib",
            |machine| machine.put(LIBRARY, "a rebuilt library"),
        ),
        ("file lib/librustc_driver-extra.so", |machine| {
            machine.put("lib/librustc_driver-extra.so", "one more");
            machine.put(
                    "lib/rustlib/manifest-rustc-x86_64-unknown-linux-gnu",
                    "file:bin/rustc\nfile:lib/librustc_driver-74f1.so\nfile:lib/librustc_driver-extra.so\n",
                );
        }),
        ("cargo commit-hash", |machine| {
            machine.answer("cargo -Vv", "3c0b534756", "4c0b534756")
        }),
        ("cfg", |machine| {
            machine.answer(
                "rustc --print cfg --target x86_64-unknown-linux-gnu",
                "sse2",
                "avx2",
            );
        }),
        ("assembly", |machine| {
            machine.answer("assembly", "mulps", "vfmadd231ps")
        }),
        ("setting profile.dev.overflow-checks", |machine| {
            machine.answer(
                CONFIG,
                r#"{"env""#,
                r#"{"profile":{"dev":{"overflow-checks":false}},"env""#,
            );
        }),
        (
            "setting target.x86_64-unknown-linux-gnu.rustflags",
            |machine| {
                machine.answer(
                    CONFIG,
                    r#"{"env""#,
                    r#"{"target":{"x86_64-unknown-linux-gnu":{"rustflags":["-Ctarget-cpu=native"]}},"env""#,
                );
            },
        ),
        ("variable RUSTFLAGS", |machine| {
            machine
                .variables
                .push(("RUSTFLAGS".into(), "-Ctarget-cpu=native".into()));
        }),
        ("variable CARGO_PROFILE_RELEASE_LTO", |machine| {
            machine
                .variables
                .push(("CARGO_PROFILE_RELEASE_LTO".into(), "fat".into()));
        }),
    ];
    for (name, change) in cases {
        let (one, mut two) = pair();
        assert!(compare(&one.record().unwrap(), &two.record().unwrap()).is_ok());
        change(&mut two);
        let problems = compare(&one.record().unwrap(), &two.record().unwrap()).unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(&format!("`{name}` differs: ")),
            "{problems:?}"
        );
        // The other way round, too: what only the first machine has is no less a difference.
        let turned = compare(&two.record().unwrap(), &one.record().unwrap()).unwrap_err();
        assert_eq!(turned.len(), 1, "{turned:?}");
    }
}

#[test]
fn a_mixed_nightly_is_refused_on_one_machine_and_on_two_that_share_it() {
    for (question, old, new, says) in [
        (
            "cargo -Vv",
            "release: 1.100.0",
            "release: 1.101.0",
            "Cargo's release",
        ),
        (
            "cargo fmt --version",
            "cea272fa35",
            "5a2be9f5f0",
            "rustfmt was built from 5a2be9f5f0",
        ),
        (
            "cargo clippy --version",
            "cea272fa35",
            "5a2be9f5f0",
            "clippy was built from 5a2be9f5f0",
        ),
        (
            "cargo clippy --version",
            " (cea272fa35 2026-09-07)",
            "",
            "does not name the commit",
        ),
        (
            "rustc -Vv",
            "commit-hash: cea272fa35",
            "commit-hash: dea272fa35",
            "does not equal qualified commit",
        ),
        (
            "rustc -Vv",
            "release: 1.100.0-nightly",
            "release: 1.100.0",
            "is not a nightly release",
        ),
    ] {
        let (mut one, _) = pair();
        one.answer(question, old, new);
        let error = one.record().unwrap_err();
        assert!(error.contains(says), "{error}");
    }

    // Two machines that agree on the wrong nightly are not what was qualified.
    let (one, two) = pair();
    let (mut one, mut two) = (one.record().unwrap(), two.record().unwrap());
    assert!(compare(&one, &two).is_ok());
    for record in [&mut one, &mut two] {
        let text = record.values.get_mut("clippy").unwrap();
        *text = text.replace("cea272fa35", "5a2be9f5f0");
    }
    let problems = compare(&one, &two).unwrap_err();
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems
            .iter()
            .all(|problem| problem.contains("mixed nightly"))
    );
}

#[test]
fn one_machine_is_not_two() {
    let (one, two) = pair();
    let (one, two) = (one.record().unwrap(), two.record().unwrap());
    assert!(compare(&one, &two).is_ok());
    assert_eq!(
        compare(&one, &one).unwrap_err(),
        ["one and two come from the same machine"]
    );
    assert!(agree(&[], COMMIT, HOST).is_err());
    assert!(agree(&[("one".into(), one.clone())], COMMIT, HOST).is_err());
    // A third log from the first machine does not hide behind two honest ones.
    let three = [
        ("one".to_string(), one.clone()),
        ("two".to_string(), two),
        ("three".to_string(), one),
    ];
    assert_eq!(
        agree(&three, COMMIT, HOST).unwrap_err(),
        ["one and three come from the same machine"]
    );
    // The number itself, which should stay on the machine, is not in the record.
    let machine = Fake::new("/opt/two", 'b');
    assert!(!machine.record().unwrap().render().contains(&"b".repeat(32)));
}

#[test]
fn a_part_that_cannot_be_examined_is_refused() {
    let cases: &[Case] = &[
        (
            "clippy-preview for x86_64-unknown-linux-gnu is not installed",
            |machine| {
                machine
                    .files
                    .remove(&Path::new(machine.folder).join(CLIPPY_FILES));
            },
        ),
        ("names no file", |machine| {
            machine.put(CLIPPY_FILES, "file:share/doc/clippy/README.md\n")
        }),
        ("is not a single file", |machine| {
            machine.put(CLIPPY_FILES, "file:bin/clippy-driver\ndir:lib/clippy\n")
        }),
        ("odd line", |machine| {
            machine.put(CLIPPY_FILES, "bin/clippy-driver\n")
        }),
        ("Cannot read /home/one/toolchain/bin/rustc", |machine| {
            machine
                .files
                .remove(Path::new("/home/one/toolchain/bin/rustc"));
        }),
        ("no assembly", |machine| {
            machine.answers.insert("assembly".into(), String::new());
        }),
        ("settings are not valid JSON", |machine| {
            machine.answers.insert(CONFIG.into(), "no".into());
        }),
        ("only Linux machines", |machine| {
            machine.files.remove(Path::new(MACHINE_ID));
        }),
        ("does not hold a machine's number", |machine| {
            machine
                .files
                .insert(MACHINE_ID.into(), "uninitialized\n".into());
        }),
    ];
    for (says, change) in cases {
        let (mut one, _) = pair();
        assert!(one.record().is_ok());
        change(&mut one);
        let error = one.record().unwrap_err();
        assert!(error.contains(*says), "{says}: {error}");
    }
}

#[test]
fn a_log_without_one_whole_record_is_refused() {
    let (one, two) = pair();
    let (one, two) = (one.record().unwrap(), two.record().unwrap());
    let line = one.render();
    assert_eq!(Record::find(line.as_bytes()).as_ref(), Ok(&one));
    for (log, says) in [
        ("REMOTE EXIT 0\n".to_string(), "no compiler record"),
        (format!("{line}\n{line}\n"), "more than one"),
        (line[..line.len() - 1].to_string(), "not valid JSON"),
        (
            line.replacen("\"machine\":", "\"host\":", 1),
            "other fields",
        ),
        (
            line.replacen(&one.machine, "ovh-b", 1),
            "does not name a machine",
        ),
        (
            line.replacen("\"cfg\":\"", "\"cfg\":7,\"was\":\"", 1),
            "`cfg` is not text",
        ),
    ] {
        let error = Record::find(log.as_bytes()).unwrap_err();
        assert!(error.contains(says), "{says}: {error}");
    }

    // Both records leave out the same thing, so they are equal; that must not count as agreement.
    let every: Vec<String> = one
        .values
        .keys()
        .filter(|name| {
            // Two parts have more files than the record insists on.
            !matches!(
                name.as_str(),
                "file bin/cargo-fmt" | "file bin/cargo-clippy"
            ) && !name.starts_with("setting ")
        })
        .cloned()
        .collect();
    assert_eq!(every.len(), 15);
    for name in every {
        let (mut one, mut two) = (one.clone(), two.clone());
        one.values.remove(&name);
        two.values.remove(&name);
        let problems = compare(&one, &two).unwrap_err();
        assert_eq!(problems.len(), 2, "{name}: {problems:?}");
    }
}

/// The real programs, files and settings of the machine that runs this test.
#[cfg(target_os = "linux")]
#[test]
fn the_compiler_that_runs_this_test_can_be_recorded() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let machine = crate::ThisMachine { root };
    let version = String::from_utf8(machine.output("rustc", &["-Vv"], &[]).unwrap()).unwrap();
    let commit = line_of(&version, "commit-hash").unwrap();
    let host = line_of(&version, "host").unwrap();
    let real = record(&machine, commit, host).unwrap();
    println!("{}", real.render());
    // The compiler, Cargo, both tools and the many libraries that `std` consists of.
    assert!(
        real.values
            .keys()
            .filter(|name| name.starts_with("file "))
            .count()
            > 40,
        "{:#?}",
        real.values.keys()
    );
    assert_eq!(real.values["setting env.TMPDIR.value"], "\"/tmp\"");
    // The compiler gives the same answer twice; otherwise no two machines could agree.
    let again = record(&machine, commit, host).unwrap();
    assert_eq!(real, again);
    let records = |other: Record| {
        [
            ("one".to_string(), real.clone()),
            ("two".to_string(), other),
        ]
    };
    assert!(agree(&records(again.clone()), commit, host).is_err());
    let elsewhere = Record {
        machine: digits(b"another machine"),
        ..again
    };
    assert_eq!(
        agree(&records(elsewhere), commit, host),
        Ok(real.values.len())
    );
}
