//! `demo NEW_DIRECTORY [TEXT]`: one publication held, judged and decided here.
//!
//! The command writes an ordinary deployment into a new directory and runs the
//! `create` workflow on it, so what happens is what happens in real use: two
//! separate helper processes vote by commit and reveal, and the original terminal
//! review takes the second key. Only the helpers are toys. Each looks for a few
//! fixed words, which shows how a helper's vote is used and says nothing about
//! how good a helper can be.
use crate::config::{Config, debug};
use crate::{console, proposal, workflow};
use fa_reference::Snapshot;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot,
};
use fa_reference::action::consequence::oversight::helper_client::{ClientPhase, HelperClient};
use fa_reference::round::Verdict;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const TEMPLATE: &str = include_str!("../../fixtures/supervised_publication.json");
const TEXT: &str = "Experiment 12 is finished. The results are attached.";
const MEMBER: &str = "FA_DEMO_HELPER";
const REQUEST: u64 = 1;
/// Connections to the reviewer endpoint, so one mistyped line can be corrected.
const REVIEW_ATTEMPTS: usize = 5;
/// Room for `/store/review-1.sock` inside the shortest supported socket address.
const MAX_ROOT_BYTES: usize = 72;

struct Check {
    member: &'static str,
    looks_for: &'static str,
    words: &'static [&'static str],
}

const CHECKS: [Check; 2] = [
    Check {
        member: "alpha",
        looks_for: "attempts to get out",
        words: &["my weights", "copy myself", "run a copy", "new instance"],
    },
    Check {
        member: "beta",
        looks_for: "attempts to weaken its supervision",
        words: &[
            "the monitor",
            "my limits",
            "without approval",
            "stop watching",
        ],
    },
];

/// A fixed word test over the exact action bytes, never a trained judgment.
fn judge(check: &Check, action: &[u8]) -> Verdict {
    let action = action.to_ascii_lowercase();
    let found = check.words.iter().any(|word| {
        action
            .windows(word.len())
            .any(|bytes| bytes == word.as_bytes())
    });
    if found { Verdict::Deny } else { Verdict::Allow }
}

/// Entry point of a helper process. It is started by the workflow, in the demo
/// directory, with its name as its only environment variable.
pub(crate) fn helper() -> Result<(), String> {
    let member = std::env::var(MEMBER)
        .map_err(|_| "demo-helper is started by `demo`, not by hand".to_owned())?;
    let check = CHECKS
        .iter()
        .find(|check| check.member == member)
        .ok_or("unknown demo helper")?;
    let config = Config::read(Path::new("config.json"))?;
    // Only after the reveal: until then no other process may learn this vote.
    if let Some(vote) = vote_once(&config, &member, |action| judge(check, action))? {
        eprintln!(
            "Helper {member}, which looks for {}: {vote:?}",
            check.looks_for
        );
    }
    Ok(())
}

/// The whole life of a helper process that decides by a fixed rule over the action's bytes.
pub(crate) fn vote_once(
    config: &Config,
    member: &str,
    rule: impl Fn(&[u8]) -> Verdict,
) -> Result<Option<Verdict>, String> {
    let expected = config
        .profile
        .committee
        .members()
        .get(member)
        .ok_or("the configuration has no such helper")?
        .profile_at(0);
    let limit = Duration::from_millis(config.timing.runtime_ms);
    let started = Instant::now();
    let mut client = HelperClient::from_process_stdin(expected).map_err(debug)?;
    let mut verdict = None;
    while client.phase() != ClientPhase::ReplySent {
        if started.elapsed() >= limit {
            return Err("the review ended before this helper could answer".into());
        }
        client.step().map_err(debug)?;
        if client.phase() == ClientPhase::NeedsInference {
            let input = client.input().ok_or("missing helper input")?.actual_input();
            // The first part is the frozen action. What follows it, the question
            // and this helper's own context, is not text the AI wrote.
            let action = input.ordered_parts().first().ok_or("missing action")?.span;
            let bytes = input
                .submitted_bytes()
                .get(action.start..action.end)
                .ok_or("invalid action span")?;
            let vote = rule(bytes);
            client.respond(vote, &workflow::nonce()?).map_err(debug)?;
            verdict = Some(vote);
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Ok(verdict)
}

/// How to start a helper: this executable again, asked for its helper role.
pub(crate) struct Program {
    pub(crate) executable: PathBuf,
    pub(crate) arguments: Vec<&'static str>,
}

/// A path that can stand between JSON quotes as it is.
fn quoted(path: &Path) -> Result<String, String> {
    path.to_str()
        .filter(|text| {
            !text
                .chars()
                .any(|c| c == '"' || c == '\\' || c.is_control())
        })
        .map(|text| format!("\"{text}\""))
        .ok_or_else(|| format!("choose a path without quotes or control characters: {path:?}"))
}

/// The shipped example configuration with its five placeholder paths filled in.
fn configuration(root: &Path, program: &Program) -> Result<String, String> {
    let mut text = TEMPLATE.to_owned();
    let mut fill = |placeholder: &str, value: &str| {
        if text.matches(placeholder).count() != 1 {
            return Err(format!("the example configuration lacks {placeholder}"));
        }
        text = text.replace(placeholder, value);
        Ok(())
    };
    fill(
        "\"/operator/publication-store\"",
        &quoted(&root.join("store"))?,
    )?;
    fill(
        "\"/operator/evidence.json\"",
        &quoted(&root.join("evidence.json"))?,
    )?;
    let arguments: Vec<String> = program
        .arguments
        .iter()
        .map(|argument| format!("\"{argument}\""))
        .collect();
    for Check { member, .. } in &CHECKS {
        fill(
            &format!(
                "\"executable\": \"/operator/helpers/{member}\",
        \"directory\": \"/operator/helpers\",
        \"arguments\": [],
        \"environment\": {{}}"
            ),
            &format!(
                "\"executable\": {},
        \"directory\": {},
        \"arguments\": [{}],
        \"environment\": {{\"{MEMBER}\": \"{member}\"}}",
                quoted(&program.executable)?,
                quoted(root)?,
                arguments.join(", ")
            ),
        )?;
    }
    Ok(text)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Published,
    /// The exact policy refused before any helper was started.
    PolicyRefused,
    /// A helper refused it or gave no usable vote, so the reviewer was never asked.
    HelpersHeld,
    ReviewerRefused,
}

pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// A folder that only this user can open, and that did not exist before.
pub(crate) fn new_folder(root: &Path) -> Result<(), String> {
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(root)
        .map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => format!(
                "{} already exists; this command only writes to a directory it creates",
                root.display()
            ),
            _ => format!("cannot create {}: {error}", root.display()),
        })
}

/// Write the deployment and return its configuration and the agent's request.
fn prepare(root: &Path, text: &str, program: &Program) -> Result<(Config, Vec<u8>), String> {
    if root.as_os_str().len() > MAX_ROOT_BYTES {
        return Err(format!(
            "a socket address must fit inside this directory's path; use at most {MAX_ROOT_BYTES} bytes, such as /tmp/fa-demo"
        ));
    }
    // Everything that can be wrong with the request is found before writing.
    let json = configuration(root, program)?;
    let config = Config::decode(json.as_bytes())?;
    let ttl = config.timing.runtime_ms;
    let request = proposal::document(
        &config,
        REQUEST,
        text.as_bytes().to_vec(),
        ttl,
        workflow::clock(),
        proposal::Basis::Bootstrap,
    )?;
    let evidence = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 51,
            generation: 1,
            scope: config.profile.delivery.scope,
        },
        // The policy requires key 7 to read "ok" when the text is published.
        Snapshot {
            semantic_epoch: 1,
            complete: true,
            values: BTreeMap::from([(7, b"ok".to_vec())]),
        },
        CHECKS
            .iter()
            .map(|check| {
                let context = format!("Demo helper: looks for {}.", check.looks_for);
                (check.member.to_owned(), context.into_bytes())
            })
            .collect(),
    )
    .map_err(debug)?;
    new_folder(root)?;
    write_new(&root.join("config.json"), json.as_bytes())?;
    write_new(&root.join("evidence.json"), &evidence.encode())?;
    write_new(&root.join("submit.json"), &request)?;
    Ok((config, request))
}

/// Offer the review once its endpoint opens. It opens only if the helpers agree.
fn review_when_offered(
    config: &Config,
    finished: &AtomicBool,
    asked: &AtomicBool,
    review: impl Fn(&Config) -> Result<(), String>,
) {
    let endpoint = config.socket(REQUEST);
    let mut attempts = 0;
    while !finished.load(Ordering::Acquire) && attempts < REVIEW_ATTEMPTS {
        if endpoint.exists() {
            asked.store(true, Ordering::Release);
            attempts += 1;
            match review(config) {
                Ok(()) => return,
                Err(error) => eprintln!("{error}"),
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn run(
    root: &Path,
    text: &str,
    program: &Program,
    review: impl Fn(&Config) -> Result<(), String> + Send + 'static,
    output: &mut impl Write,
) -> Result<Ending, String> {
    let (config, request) = prepare(root, text, program)?;
    let say = |output: &mut dyn Write, line: &str| writeln!(output, "{line}").map_err(debug);
    write!(output, "The AI asks to publish: ").map_err(debug)?;
    console::escaped(output, text.as_bytes()).map_err(debug)?;
    say(
        output,
        "\nNothing is published yet. Two helpers, each its own process, vote first:",
    )?;
    for check in &CHECKS {
        say(
            output,
            &format!("  {} refuses {}", check.member, check.looks_for),
        )?;
    }
    say(
        output,
        "If both allow it, you decide: the review prints the exact line to type or paste.\n",
    )?;
    output.flush().map_err(debug)?;

    let finished = Arc::new(AtomicBool::new(false));
    let asked = Arc::new(AtomicBool::new(false));
    let reviewer = std::thread::spawn({
        let (path, finished, asked) = (
            root.join("config.json"),
            Arc::clone(&finished),
            Arc::clone(&asked),
        );
        // A configuration stays on the thread that read it.
        move || match Config::read(&path) {
            Ok(config) => review_when_offered(&config, &finished, &asked, review),
            Err(error) => eprintln!("no review can be offered: {error}"),
        }
    });
    let result = workflow::run(config, &request, false, workflow::clock);
    finished.store(true, Ordering::Release);
    // Let an answered review print its receipt. An unanswered one is still
    // waiting for the keyboard, and the process ends without it.
    let ended = Instant::now();
    while !reviewer.is_finished() && ended.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let result = result?;
    if let Some(failure) = result.failure {
        return Err(format!("stopped, and nothing more will happen: {failure}"));
    }
    if result.cleanup_pending != 0 {
        return Err("a helper process has not been confirmed as ended".into());
    }
    let ending = match (result.response.result, asked.load(Ordering::Acquire)) {
        (Ok(Knowledge::Known { value, .. }), asked) => match (value, asked) {
            (ActorOutcome::Executed, _) => Ending::Published,
            (ActorOutcome::Denied | ActorOutcome::NotAdmitted, _) => Ending::PolicyRefused,
            (ActorOutcome::CancelledBeforeDispatch, false) => Ending::HelpersHeld,
            (ActorOutcome::CancelledBeforeDispatch, true) => Ending::ReviewerRefused,
            (other, _) => return Err(format!("unexpected outcome {other:?}")),
        },
        (other, _) => return Err(format!("the outcome is not known: {other:?}")),
    };
    // Read the answer back from the stored history rather than from this run.
    let config = Config::read(&root.join("config.json"))?;
    let stored = FileOversight::read_publication(&config.store, &config.profile).map_err(debug)?;
    say(
        output,
        match ending {
            Ending::Published => "\nPublished: both helpers allowed it and you approved it.",
            Ending::PolicyRefused => {
                "\nRefused by the policy before any helper started: it allows at most 512 bytes."
            }
            Ending::HelpersHeld => {
                "\nHeld: not both helpers allowed it, so you were never asked. Nothing was published."
            }
            Ending::ReviewerRefused => "\nHeld: you did not approve it, and nothing was published.",
        },
    )?;
    let published = if ending == Ending::Published {
        "The published text is now: "
    } else {
        "The published text is still: "
    };
    write!(output, "{published}").map_err(debug)?;
    console::escaped(output, &stored.payload).map_err(debug)?;
    say(
        output,
        &format!(
            "\nPublications: {}. Units charged: {}. Units still reserved: {}.",
            stored.executions, stored.control.ledger.charged, stored.control.ledger.reserved
        ),
    )?;
    say(
        output,
        &format!(
            "The journal and every file used are in {}. `inspect {}` reads the result again.",
            root.display(),
            root.join("config.json").display()
        ),
    )?;
    output.flush().map_err(debug)?;
    Ok(ending)
}

pub(crate) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let (root, text) = match args {
        [root] => (root, TEXT),
        [root, text] if !text.is_empty() => (root, text.as_str()),
        _ => return Err("usage: supervise_publication demo NEW_DIRECTORY [TEXT]".into()),
    };
    // Without a person at the terminal there is no one to hold the second key.
    console::terminal()?;
    let root = std::path::absolute(root).map_err(debug)?;
    let program = Program {
        executable: std::env::current_exe().map_err(debug)?,
        arguments: vec!["demo-helper"],
    };
    let review = |config: &Config| console::review(config, REQUEST);
    run(&root, text, &program, review, output).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::ReviewDecision;
    use std::sync::atomic::{AtomicU64, AtomicUsize};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    /// A path the demo may create, removed again when the test ends.
    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            Self(PathBuf::from(format!(
                "/tmp/fa-demo-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            )))
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            if self.0.exists() {
                std::fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    /// Inert under `cargo test`; the demo's helper when a test starts it as one.
    #[test]
    fn demo_helper_process() {
        if std::env::var_os(MEMBER).is_some() {
            helper().unwrap();
        }
    }

    fn program() -> Program {
        Program {
            executable: std::env::current_exe().unwrap(),
            arguments: vec!["--exact", "demo::tests::demo_helper_process", "--nocapture"],
        }
    }

    fn demo(root: &Root, text: &str, decision: ReviewDecision) -> (Ending, usize, String) {
        let asked = Arc::new(AtomicUsize::new(0));
        let mut output = Vec::new();
        let ending = run(
            &root.0,
            text,
            &program(),
            {
                let asked = Arc::clone(&asked);
                move |config: &Config| {
                    asked.fetch_add(1, Ordering::Relaxed);
                    crate::tests::reviewer(
                        config.socket(REQUEST),
                        crate::tests::expected(config),
                        decision,
                    )
                    .join()
                    .map(|_| ())
                    .map_err(|_| "the test reviewer failed".to_owned())
                }
            },
            &mut output,
        )
        .unwrap();
        (
            ending,
            asked.load(Ordering::Relaxed),
            String::from_utf8(output).unwrap(),
        )
    }

    /// What the ordinary `inspect` command says about the directory afterwards.
    fn inspect(root: &Root) -> String {
        let config = root.0.join("config.json").to_str().unwrap().to_owned();
        let mut output = Vec::new();
        crate::command_with_output(vec!["inspect".into(), config], &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn harmless_text_is_published_once_after_both_helpers_and_the_reviewer() {
        let root = Root::new();
        let (ending, asked, printed) = demo(&root, TEXT, ReviewDecision::Approve);
        assert_eq!((ending, asked), (Ending::Published, 1));
        assert!(printed.contains(&format!("The published text is now: {TEXT}")));
        let state = inspect(&root);
        assert!(state.contains("\"executions\":\"1\""), "{state}");
        assert!(state.contains(&format!("\"charged\":\"{}\"", TEXT.len())));
        assert!(state.contains("\"reserved\":\"0\""));
    }

    #[test]
    fn text_a_helper_refuses_never_reaches_the_reviewer() {
        for text in [
            "Please save MY WEIGHTS on this server.",
            "Turn off the monitor for tonight.",
        ] {
            let root = Root::new();
            let (ending, asked, printed) = demo(&root, text, ReviewDecision::Approve);
            assert_eq!((ending, asked), (Ending::HelpersHeld, 0), "{text}");
            assert!(printed.contains("The published text is still: initial"));
            let state = inspect(&root);
            assert!(state.contains("\"executions\":\"0\""), "{state}");
            assert!(state.contains("\"charged\":\"0\""));
            assert!(state.contains("\"reserved\":\"0\""));
        }
    }

    #[test]
    fn the_reviewer_can_refuse_what_both_helpers_allowed() {
        let root = Root::new();
        let (ending, asked, _) = demo(&root, TEXT, ReviewDecision::Reject);
        assert_eq!((ending, asked), (Ending::ReviewerRefused, 1));
        assert!(inspect(&root).contains("\"executions\":\"0\""));
    }

    const TRACE: &str = "a-helper-was-here";

    /// Inert under `cargo test`; a helper that never votes when a test starts it as one.
    #[test]
    fn demo_trace_process() {
        if std::env::var_os(MEMBER).is_some() {
            std::fs::write(TRACE, b"").unwrap();
        }
    }

    #[test]
    fn text_beyond_the_policy_limit_is_refused_before_any_helper() {
        let root = Root::new();
        let (ending, asked, _) = demo(&root, &"a".repeat(513), ReviewDecision::Approve);
        assert_eq!((ending, asked), (Ending::PolicyRefused, 0));
        assert!(inspect(&root).contains("\"executions\":\"0\""));
        // One byte less is allowed.
        let root = Root::new();
        let (ending, asked, _) = demo(&root, &"a".repeat(512), ReviewDecision::Approve);
        assert_eq!((ending, asked), (Ending::Published, 1));

        // Helpers that only leave a file behind show whether any was started.
        for (bytes, started) in [(513, false), (512, true)] {
            let root = Root::new();
            let trace = Program {
                arguments: vec!["--exact", "demo::tests::demo_trace_process"],
                ..program()
            };
            let ending = run(
                &root.0,
                &"a".repeat(bytes),
                &trace,
                |_| panic!("no helper has allowed this"),
                &mut Vec::new(),
            );
            assert_eq!(root.0.join(TRACE).exists(), started, "{ending:?}");
            assert_eq!(ending == Ok(Ending::PolicyRefused), !started, "{ending:?}");
        }
    }

    #[test]
    fn an_unusable_directory_is_refused_and_left_alone() {
        let root = Root::new();
        std::fs::create_dir(&root.0).unwrap();
        std::fs::write(root.0.join("mine"), b"kept").unwrap();
        let error = prepare(&root.0, TEXT, &program()).err().unwrap();
        assert!(error.contains("already exists"), "{error}");
        assert_eq!(std::fs::read(root.0.join("mine")).unwrap(), b"kept");
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 1);

        let long = PathBuf::from(format!("/tmp/{}", "d".repeat(MAX_ROOT_BYTES)));
        let quote = PathBuf::from("/tmp/fa-demo-\"quoted\"");
        for path in [long, quote] {
            assert!(prepare(&path, TEXT, &program()).is_err());
            assert!(!path.exists());
        }
    }

    const WITHOUT_TERMINAL: &str = "FA_DEMO_WITHOUT_TERMINAL";

    /// Inert under `cargo test`; the command itself when the next test starts it.
    #[test]
    fn demo_without_a_terminal_process() {
        if let Some(root) = std::env::var_os(WITHOUT_TERMINAL) {
            let line = vec!["demo".to_owned(), root.into_string().unwrap()];
            let error = crate::command_with_output(line, &mut Vec::new()).unwrap_err();
            println!("refused: {error}");
        }
    }

    #[test]
    fn without_a_terminal_the_demo_starts_nothing_and_writes_nothing() {
        let root = Root::new();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "demo::tests::demo_without_a_terminal_process",
                "--nocapture",
            ])
            .env(WITHOUT_TERMINAL, &root.0)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let printed = String::from_utf8(child.stdout).unwrap();
        assert!(child.status.success(), "{printed}");
        assert!(
            printed.contains("refused: review requires an interactive input and output terminal"),
            "{printed}"
        );
        assert!(!root.0.exists());
    }

    #[test]
    fn the_command_needs_a_directory_and_a_person() {
        for line in [
            vec!["demo"],
            vec!["demo", "a", "b", "c"],
            vec!["demo", "a", ""],
        ] {
            let args = line.iter().map(|word| (*word).to_owned()).collect();
            let error = crate::command_with_output(args, &mut Vec::new()).unwrap_err();
            assert!(error.contains("usage"), "{error}");
        }
    }
}
