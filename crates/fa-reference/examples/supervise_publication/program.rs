//! One program chosen by the operator, run once with fixed limits.
//!
//! The runner uses this for approved commands, the actor loop for its model and
//! a helper for its judge. The program gets a document on its standard input and
//! nothing else: no inherited environment, no shell and no search path. Its
//! output is kept up to a limit and counted beyond it.
use crate::config::{Fields, absolute, array, debug, object, text};
use fa_reference::action::consequence::oversight::helper_processes::HelperProgram;
#[cfg(target_os = "linux")]
use fa_reference::action::consequence::oversight::helper_processes::argument_paths;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Time for a killed program, and what it started, to be confirmed gone.
const END: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub(crate) struct Program {
    executable: PathBuf,
    directory: PathBuf,
    arguments: Vec<OsString>,
    environment: BTreeMap<OsString, OsString>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub time: Duration,
    /// Bytes kept of each output stream.
    pub output: usize,
    pub poll: Duration,
}

/// The first bytes of one output stream and how many there were in all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Captured {
    pub bytes: Vec<u8>,
    pub total: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    /// It ended by itself and closed its output, so nothing it started still writes.
    Exited(i32),
    Signalled(i32),
    TimeLimit,
    /// The caller no longer allowed it to run.
    Interrupted(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Finished {
    pub ending: Ending,
    pub stdout: Captured,
    pub stderr: Captured,
    /// False if the program, or something it started that still holds its
    /// output, may be running.
    pub over: bool,
}

impl Finished {
    /// How it ended and the start of what it wrote to its error output, for the
    /// operator. That text may repeat what an AI wrote, so nothing in it can
    /// control a terminal.
    pub(crate) fn failure(&self) -> String {
        let said = self.stderr.bytes.trim_ascii();
        let said = String::from_utf8_lossy(&said[..said.len().min(400)]);
        if said.is_empty() {
            return format!("{:?}", self.ending);
        }
        format!("{:?}, and it says {said:?}", self.ending)
    }
}

pub(crate) fn hex_text(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// A JSON string without raw control characters.
pub(crate) fn quote(text: &str) -> String {
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            c if c.is_control() => {
                let _ = write!(quoted, "\\u{:04x}", c as u32);
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Nothing was started, so the program had no effect.
#[derive(Debug)]
pub(crate) struct NotStarted(pub String);

#[derive(Default)]
struct Stream {
    captured: Captured,
    closed: bool,
}

/// Keep reading after the limit, so that a program never blocks on its output.
fn collect(mut from: impl Read, limit: usize, into: &Mutex<Stream>) {
    let mut buffer = [0_u8; 8192];
    loop {
        let read = match from.read(&mut buffer) {
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => 0,
        };
        let mut stream = into.lock().unwrap_or_else(PoisonError::into_inner);
        if read == 0 {
            stream.closed = true;
            return;
        }
        let room = limit.saturating_sub(stream.captured.bytes.len());
        let kept = room.min(read);
        stream.captured.bytes.extend_from_slice(&buffer[..kept]);
        stream.captured.total = stream.captured.total.saturating_add(read as u64);
    }
}

fn closed(stream: &Mutex<Stream>) -> bool {
    stream.lock().unwrap_or_else(PoisonError::into_inner).closed
}

fn taken(stream: &Mutex<Stream>) -> Captured {
    stream
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .captured
        .clone()
}

fn pipe() -> Result<(io::PipeReader, io::PipeWriter), NotStarted> {
    io::pipe().map_err(|error| NotStarted(format!("cannot open a pipe: {error}")))
}

fn background(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), NotStarted> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map(drop)
        .map_err(|error| NotStarted(format!("cannot start a reader: {error}")))
}

/// Kill the program if it still runs. Something it started may live on; that is
/// seen by its hold on the output, unless it has closed that too.
fn end(child: &mut Child, streams: &[Arc<Mutex<Stream>>; 2], poll: Duration) -> bool {
    let started = Instant::now();
    // An already ended program is an error here and is found by `try_wait`.
    let _ = child.kill();
    loop {
        if matches!(child.try_wait(), Ok(Some(_))) && streams.iter().all(|s| closed(s)) {
            return true;
        }
        if started.elapsed() >= END {
            return false;
        }
        std::thread::sleep(poll);
    }
}

fn exited(status: ExitStatus) -> Ending {
    match status.code() {
        Some(code) => Ending::Exited(code),
        None => Ending::Signalled(status.signal().unwrap_or(0)),
    }
}

impl Program {
    /// `{"executable":..., "directory":..., "arguments":[...], "environment":{...}}`,
    /// the same four fields and limits as a helper in the main configuration.
    pub(crate) fn read(mut fields: Fields) -> Result<Self, String> {
        let program = Self {
            executable: absolute(fields.text("executable")?)?,
            directory: absolute(fields.text("directory")?)?,
            arguments: array(fields.take("arguments")?)?
                .into_iter()
                .map(|value| text(value).map(OsString::from))
                .collect::<Result<Vec<_>, _>>()?,
            environment: object(fields.take("environment")?, "environment")?
                .into_iter()
                .map(|(key, value)| Ok((OsString::from(key), OsString::from(text(value)?))))
                .collect::<Result<BTreeMap<_, _>, String>>()?,
        };
        fields.end()?;
        HelperProgram::new(
            program.executable.clone(),
            program.directory.clone(),
            program.arguments.clone(),
            program.environment.clone(),
        )
        .map_err(debug)?;
        Ok(program)
    }

    /// Whether an argument names this file: alone, as in `--key=PATH`, or as in `@PATH`.
    pub(crate) fn names_file(&self, path: &Path) -> bool {
        let path = path.as_os_str().as_bytes();
        let names = |argument: &OsString| {
            let before = argument.as_bytes().strip_suffix(path);
            before.is_some_and(|before| before.last().is_none_or(|b| matches!(b, b'=' | b'@')))
        };
        self.arguments.iter().any(names)
    }

    pub(crate) fn has_set(&self, name: &str) -> bool {
        self.environment.contains_key(OsStr::new(name))
    }

    /// The same program with one more entry in its environment, which only its own account
    /// and the administrator can read.
    pub(crate) fn with_secret(&self, name: &str, secret: Vec<u8>) -> Self {
        let mut program = self.clone();
        program
            .environment
            .insert(OsString::from(name), OsString::from_vec(secret));
        program
    }

    /// The program, its folder and the files that its arguments may name.
    #[cfg(target_os = "linux")]
    pub(crate) fn paths(&self) -> (PathBuf, PathBuf, Vec<PathBuf>) {
        (
            self.executable.clone(),
            self.directory.clone(),
            argument_paths(&self.directory, &self.arguments).collect(),
        )
    }

    /// Give `input` to the program and wait for its end. `allowed` is asked at
    /// every turn; its first refusal ends the program.
    pub(crate) fn run(
        &self,
        input: Vec<u8>,
        limits: &Limits,
        allowed: impl FnMut() -> Result<(), String>,
    ) -> Result<Finished, NotStarted> {
        let (stdin, mut feed) = pipe()?;
        // This ends when the program has closed its input, or was never started.
        background("program-input", move || {
            // A program may end without reading everything it was given.
            let _ = feed.write_all(&input);
        })?;
        self.run_on(Stdio::from(stdin), limits, allowed)
    }

    /// The same with an input that is already open, such as a file.
    pub(crate) fn run_on(
        &self,
        input: Stdio,
        limits: &Limits,
        mut allowed: impl FnMut() -> Result<(), String>,
    ) -> Result<Finished, NotStarted> {
        let (from_stdout, stdout) = pipe()?;
        let (from_stderr, stderr) = pipe()?;
        let streams = [
            Arc::new(Mutex::new(Stream::default())),
            Arc::new(Mutex::new(Stream::default())),
        ];
        // Whatever can fail comes before the start, so that a failure means the
        // program never ran. These threads end when the program's pipes close.
        for (from, stream) in [(from_stdout, &streams[0]), (from_stderr, &streams[1])] {
            let (stream, limit) = (Arc::clone(stream), limits.output);
            background("program-output", move || collect(from, limit, &stream))?;
        }
        let mut child = {
            let mut command = Command::new(&self.executable);
            command
                .args(&self.arguments)
                .current_dir(&self.directory)
                .env_clear()
                .envs(&self.environment)
                .stdin(input)
                .stdout(Stdio::from(stdout))
                .stderr(Stdio::from(stderr));
            command
                .spawn()
                .map_err(|error| NotStarted(format!("cannot start the program: {error}")))?
            // The command and its ends of the pipes are dropped here. Otherwise
            // the readers would never see the end of the output.
        };
        let started = Instant::now();
        let mut status = None;
        let ending = loop {
            if status.is_none() {
                match child.try_wait() {
                    Ok(found) => status = found,
                    Err(error) => {
                        break Ending::Interrupted(format!("cannot observe the program: {error}"));
                    }
                }
            }
            // Output that is still open belongs to something the program left
            // behind. Its work is not over until that has ended too.
            if let Some(status) = status
                && streams.iter().all(|stream| closed(stream))
            {
                break exited(status);
            }
            if let Err(reason) = allowed() {
                break Ending::Interrupted(reason);
            }
            if started.elapsed() >= limits.time {
                break Ending::TimeLimit;
            }
            std::thread::sleep(limits.poll);
        };
        let ended_itself = matches!(ending, Ending::Exited(_) | Ending::Signalled(_));
        let over = ended_itself || end(&mut child, &streams, limits.poll);
        Ok(Finished {
            ending,
            stdout: taken(&streams[0]),
            stderr: taken(&streams[1]),
            over,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::hex;
    use fa_reference::strict_json;

    /// A shell with a fixed search path, which the tests may use as any program.
    pub(crate) fn shell(arguments: &[&str]) -> Program {
        shell_in(Path::new("/"), arguments)
    }

    pub(crate) fn shell_in(directory: &Path, arguments: &[&str]) -> Program {
        Program {
            executable: "/bin/sh".into(),
            directory: directory.into(),
            arguments: arguments.iter().map(OsString::from).collect(),
            environment: BTreeMap::from([("PATH".into(), "/usr/bin:/bin".into())]),
        }
    }

    fn limits(time: Duration, output: usize) -> Limits {
        Limits {
            time,
            output,
            poll: Duration::from_millis(2),
        }
    }

    const LONG: Duration = Duration::from_secs(30);

    #[test]
    fn any_text_survives_quoting() {
        let text = "a \"b\" \\ \n\r\t\0\u{1b}[31m \u{7f} \u{85} \u{2028} grüße";
        assert!(!quote(text).chars().any(char::is_control));
        let read = strict_json::parse(quote(text).as_bytes(), strict_json::Limits::default());
        assert_eq!(read.unwrap().as_str(), Some(text));
        assert_eq!(hex(&hex_text(text.as_bytes())).unwrap(), text.as_bytes());
    }

    #[test]
    fn a_program_gets_its_input_and_both_outputs_are_kept_with_its_status() {
        let input = vec![b'x'; 300_000];
        let program = shell(&["-c", "wc -c | tr -d ' \\n'; printf wrong >&2; exit 3"]);
        let finished = program.run(input, &limits(LONG, 64), || Ok(())).unwrap();
        assert_eq!(finished.ending, Ending::Exited(3));
        assert_eq!(finished.stdout.bytes, b"300000");
        assert_eq!(finished.stdout.total, 6);
        assert_eq!(finished.stderr.bytes, b"wrong");
        assert!(finished.over);
    }

    #[test]
    fn a_failure_is_told_with_the_programs_own_words_and_cannot_control_a_terminal() {
        let told = |script| {
            let program = shell(&["-c", script]);
            let finished = program.run(Vec::new(), &limits(LONG, 1024), || Ok(()));
            finished.unwrap().failure()
        };
        assert_eq!(told("exit 3"), "Exited(3)");
        assert_eq!(
            told("echo 'no key' >&2; exit 1"),
            r#"Exited(1), and it says "no key""#
        );
        let hostile = told(r"printf 'a\033[2Jb\nc\302\233d\342\200\256e' >&2; exit 1");
        assert!(
            hostile.is_ascii() && !hostile.chars().any(char::is_control),
            "{hostile}"
        );
        assert!(told("head -c 1000 /dev/zero | tr '\\0' x >&2").len() < 450);
    }

    #[test]
    fn output_beyond_the_limit_is_counted_and_never_blocks_the_program() {
        let program = shell(&["-c", "head -c 500000 /dev/zero"]);
        let finished = program
            .run(Vec::new(), &limits(LONG, 10), || Ok(()))
            .unwrap();
        assert_eq!(finished.ending, Ending::Exited(0));
        assert_eq!(finished.stdout.bytes, [0; 10]);
        assert_eq!(finished.stdout.total, 500_000);
    }

    #[test]
    fn a_program_is_not_over_while_something_it_started_still_holds_its_output() {
        // The shell itself ends at once in both cases.
        let program = shell(&["-c", "(sleep 0.3; printf late) & exit 0"]);
        let finished = program
            .run(Vec::new(), &limits(LONG, 64), || Ok(()))
            .unwrap();
        assert_eq!(finished.ending, Ending::Exited(0));
        assert_eq!(finished.stdout.bytes, b"late");

        let program = shell(&["-c", "sleep 5 & exit 0"]);
        let short = limits(Duration::from_millis(200), 64);
        let finished = program.run(Vec::new(), &short, || Ok(())).unwrap();
        assert_eq!(finished.ending, Ending::TimeLimit);
        assert!(!finished.over, "the sleeper is still there");
    }

    #[test]
    fn a_refusal_ends_a_running_program() {
        let started = Instant::now();
        let finished = shell(&["-c", "exec sleep 20"])
            .run(Vec::new(), &limits(LONG, 64), || {
                if started.elapsed() < Duration::from_millis(100) {
                    Ok(())
                } else {
                    Err("no longer".into())
                }
            })
            .unwrap();
        assert_eq!(finished.ending, Ending::Interrupted("no longer".into()));
        assert!(finished.over);
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn a_program_that_cannot_start_is_told_apart_from_one_that_failed() {
        let mut missing = shell(&[]);
        missing.executable = "/nonexistent/program".into();
        assert!(
            missing
                .run(Vec::new(), &limits(LONG, 64), || Ok(()))
                .is_err()
        );
        let finished = shell(&["-c", "kill -9 $$"])
            .run(Vec::new(), &limits(LONG, 64), || Ok(()))
            .unwrap();
        assert_eq!(finished.ending, Ending::Signalled(9));
    }

    #[test]
    fn nothing_of_the_callers_environment_reaches_the_program() {
        // Cargo sets this for every test it runs.
        assert!(std::env::vars_os().count() > 1);
        let finished = shell(&["-c", "env | grep -v -e ^PATH= -e ^PWD= -e ^SHLVL= -e ^_"])
            .run(Vec::new(), &limits(LONG, 4096), || Ok(()))
            .unwrap();
        assert_eq!(finished.stdout.bytes, b"");
        assert_eq!(finished.ending, Ending::Exited(1));
    }
}
