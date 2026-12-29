//! The model of races, crashes and lost messages under `formal/tla/`, checked where TLC
//! is installed.
//!
//! TLC is no part of the build and is never fetched. Without it only the text is
//! compared, and the answer is a skip with its reason, never a pass.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

const FOLDER: &str = "formal/tla";
const MODEL: &str = "Authority.tla";
/// Where `tla2tools.jar` is, on a machine that has it.
pub const JAR: &str = "TLA2TOOLS_JAR";
const INTACT: &str = "nothing";
const CLEAN: &str = "Model checking completed. No error has been found.";
/// TLC is mostly waiting for its own start, but this machine may have other work.
const AT_ONCE: usize = 4;

/// The protocol as it is. Nothing may be found.
const SIZES: [&str; 3] = ["Crash", "CrashStop", "Stop"];

/// The protocol without one of its rules, and what must be found then.
const BROKEN: [(&str, &str, &str); 11] = [
    ("silence is a refund", "Crash", "ExecutedIsCharged"),
    ("the ledger is rewound too", "Crash", "NoResurrection"),
    ("the endpoint forgets", "Crash", "ExecutedOnce"),
    ("sent before it is written", "Crash", "ExecutedIsCharged"),
    ("an old permit still works", "Crash", "Conserved"),
    (
        "a restart gives back what was sent",
        "Crash",
        "ExecutedIsCharged",
    ),
    ("a missing record is a proof", "Crash", "ExecutedIsCharged"),
    (
        "the lease is not checked",
        "CrashStop",
        "StoppedStaysStopped",
    ),
    (
        "a stopped domain goes on",
        "CrashStop",
        "StoppedStaysStopped",
    ),
    (
        "told to stop is stopped",
        "CrashStop",
        "StoppedStaysStopped",
    ),
    (
        "an early list is complete",
        "CrashStop",
        "NothingUnreported",
    ),
];

/// Claims that the intact protocol must refute. If one held, the check of that size
/// would never have seen what it is about.
const REACHED: [(&str, &str); 2] = [("Crash", "NothingSettles"), ("Stop", "NothingCompletes")];

/// What TLC said about one configuration.
#[derive(Clone, Debug)]
pub struct Answer {
    pub succeeded: bool,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Checked { version: String, states: u64 },
    Skipped(String),
}

/// One configuration, and what TLC should make of it.
pub struct Run {
    name: String,
    config: String,
    /// The property that TLC must find violated, or none.
    finds: Option<&'static str>,
}

/// A path that is set and wrong is an error: whoever set it wanted the check.
pub fn installed_tlc(jar: Option<PathBuf>) -> Result<Result<PathBuf, String>, String> {
    match jar {
        None => Ok(Err(format!("{JAR} does not say where tla2tools.jar is"))),
        Some(jar) if jar.is_file() => Ok(Ok(jar)),
        Some(jar) => Err(format!("{JAR} is {}, which is no file", jar.display())),
    }
}

/// Runs TLC on the model with this configuration, in a folder of its own.
pub fn run_tlc(root: &Path, jar: &Path, run: &Run) -> Result<Answer, String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = env::temp_dir().join(format!(
        "fa-races-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let cannot = |error: std::io::Error| format!("Cannot prepare {}: {error}", folder.display());
    fs::create_dir(&folder).map_err(cannot)?;
    let file = folder.join("Run.cfg");
    fs::write(&file, &run.config).map_err(cannot)?;
    println!("EXECUTE TLC on {MODEL}: {}", run.name);
    // With one thread it finds the same thing first every time. Where it must find
    // nothing, the order does not matter.
    let threads = if run.finds.is_some() { "1" } else { "4" };
    let output = Command::new("java")
        .args(["-XX:+UseParallelGC", "-Xmx1200m", "-cp"])
        .arg(jar)
        .args(["tlc2.TLC", "-nowarning", "-noGenerateSpecTE"])
        .args(["-workers", threads, "-metadir"])
        .arg(folder.join("states"))
        .arg("-config")
        .arg(&file)
        .arg(root.join(FOLDER).join(MODEL))
        .output()
        .map_err(|error| format!("Cannot execute java: {error}"));
    fs::remove_dir_all(&folder).map_err(cannot)?;
    let output = output?;
    Ok(Answer {
        succeeded: output.status.success(),
        text: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    })
}

/// `tlc` runs TLC on one configuration, or says why it cannot.
pub fn check(
    root: &Path,
    tlc: Result<impl Fn(&Run) -> Result<Answer, String> + Sync, String>,
) -> Result<Outcome, String> {
    let runs = runs(root)?;
    let tlc = match tlc {
        Ok(tlc) => tlc,
        Err(reason) => return Ok(Outcome::Skipped(reason)),
    };
    let next = AtomicUsize::new(0);
    let answers = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                while let Some(run) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let judged = tlc(run).and_then(|answer| judge(run, &answer));
                    answers
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(judged);
                }
            });
        }
    });
    let mut version = None;
    let mut states = 0;
    let answers = answers
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if answers.len() != runs.len() {
        return Err("Not every configuration of the race model was run".into());
    }
    for answer in answers {
        let (by, seen) = answer?;
        version.get_or_insert(by);
        states += seen;
    }
    Ok(Outcome::Checked {
        version: version.unwrap_or_default(),
        states,
    })
}

/// Every configuration to run. The model and this list must name the same rules, or a
/// rule could be left out of the model's checks without anyone seeing it.
fn runs(root: &Path) -> Result<Vec<Run>, String> {
    let model = read(root, MODEL)?;
    let in_model: BTreeSet<&str> = ["Broken = \"", "Broken # \""]
        .into_iter()
        .flat_map(|start| model.split(start).skip(1))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let listed: BTreeSet<&str> = BROKEN.iter().map(|(rule, _, _)| *rule).collect();
    if let Some(rule) = in_model.symmetric_difference(&listed).next() {
        return Err(format!(
            "`{rule}` is a broken rule in only one of {MODEL} and xtask/src/races.rs"
        ));
    }
    let intact = format!("Broken = \"{INTACT}\"");
    let mut runs = Vec::new();
    for size in SIZES {
        let config = read(root, &format!("{size}.cfg"))?;
        if config.matches(&intact).count() != 1 {
            return Err(format!("{size}.cfg does not check the protocol as it is"));
        }
        let invariants = config
            .lines()
            .find(|line| line.starts_with("INVARIANTS "))
            .ok_or_else(|| format!("{size}.cfg names no invariants"))?;
        for (claim, config) in REACHED
            .iter()
            .filter(|(of, _)| *of == size)
            .map(|(_, claim)| {
                (
                    *claim,
                    config.replace(invariants, &format!("INVARIANTS {claim}")),
                )
            })
        {
            runs.push(Run {
                name: format!("{size}, {claim}"),
                config,
                finds: Some(claim),
            });
        }
        for (rule, _, property) in BROKEN.iter().filter(|(_, of, _)| *of == size) {
            runs.push(Run {
                name: format!("{size}, {rule}"),
                config: config.replace(&intact, &format!("Broken = \"{rule}\"")),
                finds: Some(property),
            });
        }
        runs.push(Run {
            name: size.into(),
            config,
            finds: None,
        });
    }
    Ok(runs)
}

fn read(root: &Path, name: &str) -> Result<String, String> {
    let file = root.join(FOLDER).join(name);
    fs::read_to_string(&file).map_err(|error| format!("Cannot read {}: {error}", file.display()))
}

/// The version of TLC and the number of states it saw, if it said what it had to.
fn judge(run: &Run, answer: &Answer) -> Result<(String, u64), String> {
    let as_expected = match run.finds {
        None => answer.succeeded && answer.text.contains(CLEAN),
        Some(property) => {
            !answer.succeeded
                && answer
                    .text
                    .lines()
                    .any(|line| line.ends_with(&format!(" {property} is violated.")))
        }
    };
    if !as_expected {
        return Err(match run.finds {
            Some(property) if answer.text.contains(CLEAN) => format!(
                "Race model [{}]: TLC found nothing, but {property} should fail here",
                run.name
            ),
            Some(property) => format!(
                "Race model [{}]: TLC did not answer that {property} is violated\n{}",
                run.name, answer.text
            ),
            None => format!("Race model [{}] failed\n{}", run.name, answer.text),
        });
    }
    let version = answer
        .text
        .lines()
        .find(|line| line.starts_with("TLC2 Version "))
        .ok_or_else(|| format!("Race model [{}]: TLC did not name its version", run.name))?;
    // "19344 states generated, 7686 distinct states found, 0 states left on queue."
    let states = answer
        .text
        .lines()
        .rev()
        .filter_map(|line| line.split(" states generated, ").nth(1))
        .find_map(|rest| rest.split(' ').next()?.replace(',', "").parse().ok())
        .ok_or_else(|| format!("Race model [{}]: TLC counted no states", run.name))?;
    Ok((version.to_owned(), states))
}

#[cfg(test)]
mod tests {
    use super::*;

    type Tlc = fn(&Run) -> Result<Answer, String>;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_owned()
    }

    fn answer(succeeded: bool, said: &str) -> Answer {
        Answer {
            succeeded,
            text: format!(
                "TLC2 Version 1\n{said}\n9 states generated, 1,005 distinct states found, 0 states left on queue.\n"
            ),
        }
    }

    /// Says about each configuration what TLC says about it.
    fn finds_what_it_should(run: &Run) -> Result<Answer, String> {
        Ok(match run.finds {
            None => answer(true, CLEAN),
            Some(property) => answer(false, &format!("Error: Invariant {property} is violated.")),
        })
    }

    fn except(changed: &'static str, other: Answer) -> Result<Outcome, String> {
        check(
            &root(),
            Ok(move |run: &Run| {
                if run.name == changed {
                    Ok(other.clone())
                } else {
                    finds_what_it_should(run)
                }
            }),
        )
    }

    #[test]
    fn a_missing_tlc_is_a_skip_and_an_installed_one_decides() {
        let missing: Result<Tlc, _> = Err("no TLC".to_owned());
        assert_eq!(
            check(&root(), missing),
            Ok(Outcome::Skipped("no TLC".into()))
        );
        assert_eq!(
            check(&root(), Ok(finds_what_it_should)),
            Ok(Outcome::Checked {
                version: "TLC2 Version 1".into(),
                states: 16 * 1005,
            })
        );
        assert!(matches!(installed_tlc(None), Ok(Err(_))));
        let file = root().join("Cargo.toml");
        assert_eq!(installed_tlc(Some(file.clone())), Ok(Ok(file)));
        assert!(installed_tlc(Some(root().join("no-such.jar"))).is_err());
    }

    #[test]
    fn a_fault_in_the_protocol_or_in_the_check_is_refused() {
        let broken = "CrashStop, the lease is not checked";
        for (name, other, says) in [
            (
                "Stop",
                answer(false, "Error: Invariant Conserved is violated."),
                "[Stop] failed",
            ),
            // Success without a word about the result is none.
            ("Stop", answer(true, ""), "[Stop] failed"),
            (broken, answer(true, CLEAN), "should fail here"),
            // A broken file does not show that the broken rule was noticed.
            (
                broken,
                answer(false, "Error: Parsing or semantic analysis failed."),
                "did not answer",
            ),
            (
                broken,
                answer(false, "Error: Invariant Conserved is violated."),
                "did not answer",
            ),
            (
                "Crash, NothingSettles",
                answer(true, CLEAN),
                "should fail here",
            ),
        ] {
            let error = except(name, other).unwrap_err();
            assert!(error.contains(says), "{error}");
        }
        let same = answer(
            false,
            "Error: Action property StoppedStaysStopped is violated.",
        );
        assert!(except(broken, same).is_ok());
    }

    #[test]
    fn each_configuration_leaves_out_one_rule_and_nothing_else() {
        let runs = runs(&root()).unwrap();
        assert_eq!(runs.len(), SIZES.len() + BROKEN.len() + REACHED.len());
        for run in &runs {
            let size = run.name.split(", ").next().unwrap();
            let intact = &runs.iter().find(|other| other.name == size).unwrap().config;
            let changed: Vec<_> = intact
                .lines()
                .zip(run.config.lines())
                .filter(|(before, after)| before != after)
                .collect();
            assert_eq!(
                changed.len(),
                usize::from(run.finds.is_some()),
                "{}",
                run.name
            );
        }
    }

    #[test]
    fn a_rule_that_only_the_model_knows_is_refused() {
        let folder = env::temp_dir().join(format!("fa-races-rules-{}", std::process::id()));
        fs::create_dir_all(folder.join(FOLDER)).unwrap();
        for name in [MODEL, "Crash.cfg", "CrashStop.cfg", "Stop.cfg"] {
            let text = read(&root(), name).unwrap();
            fs::write(folder.join(FOLDER).join(name), text).unwrap();
        }
        let same = runs(&folder).map(|runs| runs.len());
        let model = read(&folder, MODEL).unwrap();
        let more = model.replacen("Broken = \"", "Broken = \"one more\" \\/ Broken = \"", 1);
        fs::write(folder.join(FOLDER).join(MODEL), more).unwrap();
        let other = runs(&folder).map(|runs| runs.len());
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(same, Ok(16));
        assert!(other.unwrap_err().contains("`one more`"));
    }
}
