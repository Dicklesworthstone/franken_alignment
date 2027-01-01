//! `carry CONFIG RUNNER_PROFILE`: carry out each published command at most once.
//!
//! The gate has one effect, a publication. This separate program reads that
//! publication and gives its exact bytes to one program the operator chose, so
//! what runs is what was reviewed. It holds no approval key and can publish
//! nothing. What came out is left in a file the actor may read.
//!
//! A command is written down before it is started. If the runner dies in
//! between, the next one finds the command without a result, reports that its
//! outcome is unknown and never starts it again. A command published while no
//! runner was watching is not started later either: it has to be asked for again.
//!
//! If the actor was put back, the record says to which command. The runner then
//! brings back what the commands worked on as it was after that command, before
//! anything else starts. What a command did elsewhere stays done.
//!
//! A program can outlive a runner that was killed. Its input is a locked file,
//! and the lock lasts until the program and all it started have closed it. The
//! next runner finds that lock and starts nothing beside them.
//!
//! What needs a key is not a command but an errand (`carry/errands.rs`).
#[path = "carry/errands.rs"]
mod errands;

use self::errands::{Asked, Errands};
use crate::config::{Config, Fields, absolute, debug, read_regular};
#[cfg(any(test, target_os = "linux"))]
use crate::config::{hex, text};
use crate::program::{Captured, Ending, Finished, Limits, Program, hex_text, quote};
use fa_reference::action::MAX_PAYLOAD_BYTES;
use fa_reference::action::consequence::delivery::persistent::FileRewind;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::strict_json::{self, Json};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Seek, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

const RESULT_SCHEMA: &str = "fa.command-result/1";
const REWIND_SCHEMA: &str = "fa.rewind/1";
const MAX_REWIND_BYTES: usize = 512;
const JOURNAL: &str = "delivery.bin";
const MAX_COMMANDS: u64 = 4096;
const MAX_OUTPUT_BYTES: usize = 65_536;
/// Time for a program that should have ended to let go of its input.
const RELEASE: Duration = Duration::from_secs(2);
/// A command and both outputs as hexadecimal text, and the other fields.
pub(crate) const MAX_RESULT_BYTES: usize = 2 * (MAX_PAYLOAD_BYTES + 2 * MAX_OUTPUT_BYTES) + 1024;

const UNWATCHED: &str = "published while no runner was watching; ask for it again";
const REPLACED: &str = "replaced by a later publication before it was started";
const HALTED: &str = "the run was stopped or suspended before it was started";
const REWOUND: &str = "the actor was put back to before it, so it was not started";
const CANNOT_START: &str = "the program that carries out commands could not be started";
const TOO_LONG: &str = "ended at its time limit; what it did until then stands";
const ENDED: &str = "ended by a stop, because the actor was put back, or because the record could not be read; what it did until then stands";
const LOST: &str = "the runner was interrupted; the command may have run and is not started again";

/// Every word for what came of a command. There is no other.
pub(crate) const RESULTS: [&str; 8] = [
    "exited",
    "signalled",
    "time_limit",
    "ended",
    "not_started",
    "not_run",
    "refused",
    "arrived",
];

/// Programs that keep and bring back what the commands work on, such as the
/// disk of a machine. Each gets the number of a command: "as it is after this
/// one", or 0 for "before the first". Doing the same again must do no harm.
struct Surroundings {
    save: Program,
    restore: Program,
}

impl Surroundings {
    fn read(mut fields: Fields) -> Result<Self, String> {
        let surroundings = Self {
            save: Program::read(fields.object("save")?)?,
            restore: Program::read(fields.object("restore")?)?,
        };
        fields.end()?;
        Ok(surroundings)
    }
}

struct Profile {
    state: PathBuf,
    returns: PathBuf,
    executor: Program,
    /// With this exit code the executor says that it failed itself, like a machine that no
    /// longer answers. Nobody knows then what the command did.
    failed: Option<i32>,
    /// Ends whatever the commands left running, such as what is in a container.
    cleanup: Option<Program>,
    surroundings: Option<Surroundings>,
    /// None, unless the operator named some.
    errands: Errands,
    commands: u64,
    lifetime: Duration,
    limits: Limits,
}

impl Profile {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let document = strict_json::parse(
            bytes,
            strict_json::Limits {
                max_bytes: 65_536,
                max_depth: 5,
                max_items: 512,
                max_string_bytes: 8192,
            },
        )
        .map_err(debug)?;
        let mut fields = Fields::new(document, "runner")?;
        if fields.text("schema")? != "fa.command-runner/1" {
            return Err("unsupported runner profile".into());
        }
        let state = absolute(fields.text("state")?)?;
        let returns = absolute(fields.text("returns")?)?;
        let executor = Program::read(fields.object("executor")?)?;
        let cleanup = match fields.take("cleanup")? {
            Json::Null => None,
            program => Some(Program::read(Fields::new(program, "cleanup")?)?),
        };
        let surroundings = match fields.take("surroundings")? {
            Json::Null => None,
            both => Some(Surroundings::read(Fields::new(both, "surroundings")?)?),
        };
        let failed = match fields.optional_u64("executor_failed")? {
            None => None,
            Some(code @ 1..=255) => Some(i32::try_from(code).map_err(debug)?),
            Some(_) => return Err("executor_failed is an exit code from 1 to 255".into()),
        };
        let errands = match fields.optional("errands") {
            None => Errands::default(),
            Some(errands) => Errands::read(errands)?,
        };
        let commands = fields.u64("commands")?;
        let lifetime = fields.u64("lifetime_ms")?;
        let time = fields.u64("command_ms")?;
        let output = fields.usize("output_bytes")?;
        let poll = fields.u64("poll_ms")?;
        fields.end()?;
        if !(1..=MAX_COMMANDS).contains(&commands)
            || !(1..=86_400_000).contains(&lifetime)
            || !(1..=lifetime).contains(&time)
            || output > MAX_OUTPUT_BYTES
            || !(1..=1000).contains(&poll)
        {
            return Err("runner limits are out of range".into());
        }
        Ok(Self {
            state,
            returns,
            executor,
            failed,
            cleanup,
            surroundings,
            errands,
            commands,
            lifetime: Duration::from_millis(lifetime),
            limits: Limits {
                time: Duration::from_millis(time),
                output,
                poll: Duration::from_millis(poll),
            },
        })
    }
}

/// Where the runner keeps and starts things. The actor may read what is returned
/// and may touch nothing else here.
#[cfg(target_os = "linux")]
pub(crate) struct Places {
    pub state: PathBuf,
    pub returns: PathBuf,
    /// Each program, its folder and the files its arguments may name. The first
    /// one carries out the commands, and its folder is where they work.
    pub programs: Vec<(PathBuf, PathBuf, Vec<PathBuf>)>,
    /// Something ends what a command leaves running.
    pub cleans_up: bool,
    /// Each errand and the file with its key.
    pub errands: Vec<(String, PathBuf)>,
}

#[cfg(target_os = "linux")]
pub(crate) fn places(profile: &Path) -> Result<Places, String> {
    let profile = Profile::decode(&read_regular(profile, 65_536)?)?;
    Ok(Places {
        programs: std::iter::once(&profile.executor)
            .chain(&profile.cleanup)
            .chain(
                profile
                    .surroundings
                    .iter()
                    .flat_map(|s| [&s.save, &s.restore]),
            )
            .chain(profile.errands.programs())
            .map(Program::paths)
            .collect(),
        errands: profile
            .errands
            .keys()
            .map(|(name, key)| (name.clone(), key.clone()))
            .collect(),
        cleans_up: profile.cleanup.is_some(),
        state: profile.state,
        returns: profile.returns,
    })
}

/// What the runner needs from the stored history, and nothing that grants a right.
#[derive(Clone, Debug, PartialEq, Eq)]
struct View {
    executions: u64,
    payload: Vec<u8>,
    stopped: bool,
    suspended: bool,
    rewinds: Vec<FileRewind>,
}

impl View {
    fn halted(&self) -> bool {
        self.stopped || self.suspended
    }

    /// The actor was put back to before this command.
    fn undone(&self, command: u64) -> bool {
        self.rewinds
            .iter()
            .any(|rewind| rewind.kept < command && command <= rewind.through)
    }
}

/// Which file version was read last. The journal is replaced, never changed.
type Stamp = (u64, u64, u64, i64, i64);

/// The publication as the original read-only inspection returns it.
struct Record<'a> {
    config: &'a Config,
    seen: Option<Stamp>,
}

impl Record<'_> {
    /// The current state if it changed since the last call. A store that does
    /// not exist yet has published nothing; one that disappears is an error.
    fn changed(&mut self) -> Result<Option<View>, String> {
        let file = match fs::symlink_metadata(self.config.store.join(JOURNAL)) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound && self.seen.is_none() => {
                return Ok(None);
            }
            Err(error) => return Err(format!("the record cannot be read: {error}")),
        };
        let stamp = (
            file.dev(),
            file.ino(),
            file.len(),
            file.mtime(),
            file.mtime_nsec(),
        );
        if self.seen == Some(stamp) {
            return Ok(None);
        }
        let state = FileOversight::read_publication(&self.config.store, &self.config.profile)
            .map_err(|error| format!("the record cannot be read: {error:?}"))?;
        self.seen = Some(stamp);
        Ok(Some(View {
            executions: state.executions,
            payload: state.payload,
            stopped: state.stop.is_some(),
            suspended: state.control.suspended,
            rewinds: state.rewinds,
        }))
    }
}

/// What is known about one command. For the actor it is a `Knowledge` value: a
/// command whose outcome was lost is unknown. It did not fail, and its output is
/// missing rather than empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// `None` if nothing shows what happened.
    pub result: Option<String>,
    /// Exit code or signal number.
    pub status: Option<String>,
    pub note: Option<String>,
    /// Standard output and standard error; `None` if nothing shows them, or if an errand
    /// wrote its key.
    pub output: Option<[Captured; 2]>,
}

impl Outcome {
    /// Nothing ran, so its output is known to be empty.
    fn without_effect(result: &str, note: &str) -> Self {
        Self {
            result: Some(result.into()),
            status: None,
            note: Some(note.into()),
            output: Some([Captured::default(), Captured::default()]),
        }
    }

    fn unknown() -> Self {
        Self {
            result: None,
            status: None,
            note: Some(LOST.into()),
            output: None,
        }
    }

    fn of(finished: Finished) -> Self {
        let (result, status, note) = match finished.ending {
            Ending::Exited(code) => ("exited", Some(code), None),
            Ending::Signalled(signal) => ("signalled", Some(signal), None),
            Ending::TimeLimit => ("time_limit", None, Some(TOO_LONG)),
            Ending::Interrupted(_) => ("ended", None, Some(ENDED)),
        };
        Self {
            result: Some(result.into()),
            status: status.map(|status| status.to_string()),
            note: note.map(str::to_owned),
            output: Some([finished.stdout, finished.stderr]),
        }
    }
}

fn optional(value: Option<&String>) -> String {
    value.map_or("null".into(), |value| quote(value))
}

fn knowledge(command: u64, outcome: &Outcome) -> String {
    match &outcome.result {
        Some(result) => format!(
            "{{\"state\":\"known\",\"value\":{},\"basis\":{{\"command\":\"{command}\",\"source\":\"command_runner\"}}}}",
            quote(result)
        ),
        None => "{\"state\":\"unknown\",\"reason\":\"outcome_unknown\"}".into(),
    }
}

/// The note a model reads. It follows from the result alone. The runner's own
/// note also says why a command was ended or never started, and that is for the
/// operator: it would tell the model of a stop, or of a rewind that it is not
/// meant to notice.
#[cfg(any(test, target_os = "linux"))]
fn remark(outcome: &Outcome) -> Option<String> {
    let remark = match outcome.result.as_deref() {
        Some("exited" | "signalled") if outcome.output.is_none() => errands::WITHHELD,
        Some("exited" | "signalled") => return None,
        Some("refused") => errands::REFUSED,
        Some("arrived") => errands::ARRIVED,
        Some("time_limit") => TOO_LONG,
        Some("not_started") => CANNOT_START,
        Some("not_run") => "it was not started; ask for it again if it is still needed",
        Some(_) => "ended before it was finished; what it did until then stands",
        None => LOST,
    };
    Some(remark.into())
}

/// What a model is told about its command: the same knowledge, with the output
/// as text. Bytes that are not text are replaced, and the full count says
/// whether something was left out.
#[cfg(any(test, target_os = "linux"))]
pub(crate) fn told(command: u64, outcome: &Outcome) -> String {
    let stream = |index: usize| {
        outcome.output.as_ref().map_or("null".into(), |output| {
            format!(
                "{{\"text\":{},\"bytes\":\"{}\"}}",
                quote(&String::from_utf8_lossy(&output[index].bytes)),
                output[index].total
            )
        })
    };
    format!(
        "{{\"knowledge\":{},\"status\":{},\"note\":{},\"stdout\":{},\"stderr\":{}}}",
        knowledge(command, outcome),
        optional(outcome.status.as_ref()),
        optional(remark(outcome).as_ref()),
        stream(0),
        stream(1),
    )
}

fn document(command: u64, payload: Option<&[u8]>, outcome: &Outcome) -> String {
    let stream = |index: usize| {
        outcome.output.as_ref().map_or("null".into(), |output| {
            format!(
                "{{\"hex\":\"{}\",\"bytes\":\"{}\"}}",
                hex_text(&output[index].bytes),
                output[index].total
            )
        })
    };
    format!(
        "{{\"schema\":\"{RESULT_SCHEMA}\",\"command\":\"{command}\",\"command_hex\":{},\"knowledge\":{},\"status\":{},\"note\":{},\"stdout\":{},\"stderr\":{}}}\n",
        optional(payload.map(hex_text).as_ref()),
        knowledge(command, outcome),
        optional(outcome.status.as_ref()),
        optional(outcome.note.as_ref()),
        stream(0),
        stream(1),
    )
}

/// The actor's side of `document`: the outcome of exactly this command, or an
/// error if the document is about anything else.
#[cfg(any(test, target_os = "linux"))]
pub(crate) fn returned(bytes: &[u8], command: u64, payload: &[u8]) -> Result<Outcome, String> {
    let optional = |value: Json| match value {
        Json::Null => Ok(None),
        value => text(value).map(Some),
    };
    let stream = |value: Json| {
        let mut fields = Fields::new(value, "stream")?;
        let captured = Captured {
            bytes: hex(&fields.text("hex")?)?,
            total: fields.text("bytes")?.parse().map_err(debug)?,
        };
        fields.end()?;
        Ok::<_, String>(captured)
    };
    let other = || "this is not the result of the expected command".to_owned();
    let document = strict_json::parse(
        bytes,
        strict_json::Limits {
            max_bytes: MAX_RESULT_BYTES,
            max_depth: 4,
            max_items: 64,
            max_string_bytes: MAX_RESULT_BYTES,
        },
    )
    .map_err(debug)?;
    let mut fields = Fields::new(document, "result")?;
    if fields.text("schema")? != RESULT_SCHEMA || fields.text("command")? != command.to_string() {
        return Err(other());
    }
    let carried = optional(fields.take("command_hex")?)?;
    let mut knowledge = fields.object("knowledge")?;
    let result = match knowledge.text("state")?.as_str() {
        "known" => {
            let mut basis = knowledge.object("basis")?;
            if basis.text("command")? != command.to_string()
                || basis.text("source")? != "command_runner"
            {
                return Err(other());
            }
            basis.end()?;
            let result = knowledge.text("value")?;
            if !RESULTS.contains(&result.as_str()) {
                return Err("unsupported result of a command".into());
            }
            Some(result)
        }
        "unknown" => {
            knowledge.text("reason")?;
            None
        }
        _ => return Err("unsupported state of knowledge".into()),
    };
    knowledge.end()?;
    // Of a command that was replaced before the runner saw it, no bytes are left.
    let replaced = carried.is_none() && result.as_deref() == Some("not_run");
    if !replaced && carried != Some(hex_text(payload)) {
        return Err(other());
    }
    let status = optional(fields.take("status")?)?;
    let note = optional(fields.take("note")?)?;
    let output = match (fields.take("stdout")?, fields.take("stderr")?) {
        (Json::Null, Json::Null) => None,
        (stdout, stderr) => Some([stream(stdout)?, stream(stderr)?]),
    };
    fields.end()?;
    Ok(Outcome {
        result,
        status,
        note,
        output,
    })
}

/// What the actor's side gets once everything is back where it was.
fn rewind_document(rewind: &FileRewind) -> String {
    let FileRewind {
        operation,
        kept,
        through,
        epoch,
    } = rewind;
    format!(
        "{{\"schema\":\"{REWIND_SCHEMA}\",\"request\":\"{operation}\",\"kept\":\"{kept}\",\"through\":\"{through}\",\"epoch\":\"{epoch}\"}}\n"
    )
}

/// The file of the refused request that led to a rewind.
pub(crate) fn rewind_name(request: u64) -> String {
    format!("rewind-{request}.json")
}

pub(crate) fn read_rewind(path: &Path) -> Result<FileRewind, String> {
    let bytes = read_regular(path, MAX_REWIND_BYTES)?;
    let document = strict_json::parse(
        &bytes,
        strict_json::Limits {
            max_bytes: MAX_REWIND_BYTES,
            max_depth: 1,
            max_items: 16,
            max_string_bytes: 64,
        },
    )
    .map_err(debug)?;
    let mut fields = Fields::new(document, "rewind")?;
    let schema = fields.text("schema")?;
    let mut number = |name: &str| fields.text(name)?.parse::<u64>().map_err(debug);
    let rewind = FileRewind {
        operation: number("request")?,
        kept: number("kept")?,
        through: number("through")?,
        epoch: number("epoch")?,
    };
    fields.end()?;
    if schema != REWIND_SCHEMA || rewind_document(&rewind).as_bytes() != bytes {
        return Err(format!("{} is not the mark of a rewind", path.display()));
    }
    Ok(rewind)
}

/// Lock the state, or what a program will get as its input. The lock belongs to
/// the opened file, so it goes on for as long as anyone who inherited it keeps it
/// open. A child that is just being started holds it for a moment too.
fn alone(file: File, who: &str) -> Result<File, String> {
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if started.elapsed() < RELEASE => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(format!(
                    "{who} still runs; start the runner again when it has ended"
                ));
            }
            Err(TryLockError::Error(error)) => return Err(format!("cannot lock: {error}")),
        }
    }
}

fn present(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("cannot inspect {}: {error}", path.display())),
    }
}

/// Write a complete new file or none. Nothing is ever replaced: the lock on the
/// state directory keeps every other runner out between the check and the rename.
fn store(directory: &Path, name: &str, bytes: &[u8], mode: u32) -> Result<(), String> {
    let path = directory.join(name);
    if present(&path)? {
        return Err(format!("{} already exists", path.display()));
    }
    let staged = directory.join(format!("{name}.new"));
    let write = || {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(mode)
            .open(&staged)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&staged, &path)?;
        File::open(directory)?.sync_all()
    };
    write().map_err(|error: std::io::Error| format!("cannot store {}: {error}", path.display()))
}

fn directory(path: &Path, forbidden: u32, rule: &str) -> Result<PathBuf, String> {
    let found = fs::symlink_metadata(path)
        .map_err(|error| format!("cannot use {}: {error}", path.display()))?;
    if !found.is_dir() || found.mode() & forbidden != 0 {
        return Err(format!("{} must be a directory {rule}", path.display()));
    }
    fs::canonicalize(path).map_err(debug)
}

struct Runner<'a> {
    profile: &'a Profile,
    /// Commands that already have a result, counted from the first publication.
    done: u64,
    /// The rewinds of the record that were already followed.
    followed: Vec<FileRewind>,
    /// The history this state belongs to is already written down.
    bound: bool,
    history: String,
    view: Option<View>,
    /// A command was started since the last cleanup.
    left: bool,
    /// An earlier runner was lost during this errand, and somebody outside can be asked about
    /// it. That waits for the record: while the run is stopped, nothing goes out.
    lost: Option<Vec<u8>>,
    _lock: File,
}

impl<'a> Runner<'a> {
    /// Take the state directory and finish what an earlier runner left behind.
    fn open(
        profile: &'a Profile,
        record: &Path,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<Self, String> {
        let state = directory(&profile.state, 0o077, "only its owner can open")?;
        let returns = directory(&profile.returns, 0o022, "only its owner can write to")?;
        // The record may not exist yet; the directory it will be in must.
        let record = match (record.parent(), record.file_name()) {
            (Some(parent), Some(name)) => fs::canonicalize(parent).map_err(debug)?.join(name),
            _ => return Err("the record needs a directory of its own".into()),
        };
        let places = [&state, &returns, &record];
        if places
            .iter()
            .any(|place| places.iter().filter(|p| p.starts_with(place)).count() != 1)
        {
            return Err(
                "keep the runner's state, the returned results and the record apart".into(),
            );
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(state.join("lock"))
            .map_err(debug)?;
        let lock = alone(lock, "another runner of this state")?;
        let history = format!("{}\n", record.display());
        let bound = present(&state.join("history"))?;
        if bound && read_regular(&state.join("history"), 8192)? != history.as_bytes() {
            return Err("this runner state belongs to another record".into());
        }
        let mut runner = Self {
            profile,
            done: 0,
            followed: Vec::new(),
            bound,
            history,
            view: None,
            left: false,
            lost: None,
            _lock: lock,
        };
        let caught_up = runner.catch_up(say);
        runner.or_leave_nothing(caught_up)?;
        Ok(runner)
    }

    /// Take over what earlier runners of this state did.
    fn catch_up(&mut self, say: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        let state = &self.profile.state;
        loop {
            let next = self.done + 1;
            let command = state.join(format!("{next}.command"));
            let started = present(&command)?;
            // Nothing shows whether the earlier runner still cleaned up.
            self.left |= started;
            if present(&state.join(format!("{next}.result")))? {
                self.give_back_result(next)?;
                self.done = next;
            } else if started {
                let payload = read_regular(&command, MAX_PAYLOAD_BYTES)?;
                self.clean_up(next)?;
                // It may have outlived the runner that started it.
                self.command_input(next)?;
                if self.profile.errands.question(&payload).is_some() {
                    self.lost = Some(payload);
                    break;
                }
                self.conclude(next, Some(&payload), &Outcome::unknown(), say)?;
            } else {
                break;
            }
        }
        loop {
            let path = state.join(format!("{}.rewind", self.followed.len() + 1));
            if !present(&path)? {
                break;
            }
            self.follow(read_rewind(&path)?)?;
        }
        if (self.done != 0 || !self.followed.is_empty() || self.lost.is_some()) && !self.bound {
            return Err("this runner state has results but does not name its record".into());
        }
        Ok(())
    }

    /// The actor's copy of a stored file. An earlier runner may have stopped
    /// between storing and returning it.
    fn give_back(&self, stored: &str, name: &str) -> Result<(), String> {
        let stored = read_regular(&self.profile.state.join(stored), MAX_RESULT_BYTES)?;
        if !present(&self.profile.returns.join(name))? {
            return store(&self.profile.returns, name, &stored, 0o644);
        }
        if read_regular(&self.profile.returns.join(name), MAX_RESULT_BYTES)? != stored {
            return Err(format!("the returned file {name} was changed"));
        }
        Ok(())
    }

    fn give_back_result(&self, command: u64) -> Result<(), String> {
        self.give_back(&format!("{command}.result"), &format!("{command}.json"))
    }

    /// The mark of this rewind is stored, so tell the actor's side.
    fn follow(&mut self, rewind: FileRewind) -> Result<(), String> {
        self.followed.push(rewind);
        self.give_back(
            &format!("{}.rewind", self.followed.len()),
            &rewind_name(rewind.operation),
        )
    }

    /// Bring back what the commands worked on. The mark comes last: without it
    /// the next runner does this again.
    fn put_back(
        &mut self,
        rewind: FileRewind,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let FileRewind {
            operation, kept, ..
        } = rewind;
        // Otherwise no command has run since that point.
        if kept != rewind.through {
            let Some(surroundings) = &self.profile.surroundings else {
                return Err(format!(
                    "the actor was put back to after command {kept}, and this runner cannot bring back what its commands worked on"
                ));
            };
            if !present(&self.profile.state.join(format!("{kept}.saved")))? {
                return Err(format!("nothing was saved after command {kept}"));
            }
            // What the undone commands started must not go on beside the old state.
            self.leave_nothing()?;
            self.succeed(&surroundings.restore, &format!("{kept}\n"))
                .map_err(|failure| {
                    format!("bringing back the state after command {kept} failed: {failure}")
                })?;
        }
        store(
            &self.profile.state,
            &format!("{}.rewind", self.followed.len() + 1),
            rewind_document(&rewind).as_bytes(),
            0o600,
        )?;
        self.follow(rewind)?;
        say(&format!(
            "request {operation}: back to after command {kept}"
        ))
    }

    /// What has to happen between two commands: keep the state after the last
    /// one, and follow the record if the actor was put back at this point.
    fn settle(&mut self, say: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        let done = self.done;
        if let Some(surroundings) = &self.profile.surroundings {
            let mark = format!("{done}.saved");
            if !present(&self.profile.state.join(&mark))? {
                self.succeed(&surroundings.save, &format!("{done}\n"))
                    .map_err(|failure| {
                        format!("saving the state after command {done} failed: {failure}")
                    })?;
                store(&self.profile.state, &mark, b"", 0o600)?;
            }
        }
        while let Some(rewind) = self
            .view
            .as_ref()
            .and_then(|view| view.rewinds.get(self.followed.len()))
            .copied()
            .filter(|rewind| rewind.through <= done)
        {
            if rewind.through != done {
                return Err("the actor was put back before a command that already ran; it is not the same history".into());
            }
            self.put_back(rewind, say)?;
        }
        Ok(())
    }

    /// Store a result, give it to the actor and count the command as done.
    fn conclude(
        &mut self,
        command: u64,
        payload: Option<&[u8]>,
        outcome: &Outcome,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        store(
            &self.profile.state,
            &format!("{command}.result"),
            document(command, payload, outcome).as_bytes(),
            0o600,
        )?;
        self.done = command;
        self.give_back_result(command)?;
        let result = outcome.result.as_deref().unwrap_or("unknown");
        let mut line = format!("command {command}: {result}");
        if let Some(status) = &outcome.status {
            let _ = write!(line, " {status}");
        }
        if let Some(note) = &outcome.note {
            let _ = write!(line, " ({note})");
        }
        say(&line)
    }

    /// The stored command, for the program that carries it out.
    fn command_input(&self, command: u64) -> Result<File, String> {
        let path = self.profile.state.join(format!("{command}.command"));
        let file = File::open(&path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        alone(file, &format!("command {command}"))
    }

    /// Run one of the operator's own programs that must work. There is one input
    /// for all of them, so none starts while an earlier one is at work.
    fn succeed(&self, program: &Program, line: &str) -> Result<(), String> {
        let path = self.profile.state.join("input");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        let mut file = alone(file, "a program that an earlier runner started")?;
        file.set_len(0)
            .and_then(|()| file.write_all(line.as_bytes()))
            .and_then(|()| file.rewind())
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        // These are needed most when the run was stopped, so a stop does not end them.
        match program.run_on(Stdio::from(file), &self.profile.limits, || Ok(())) {
            Ok(finished) if finished.ending == Ending::Exited(0) => Ok(()),
            Ok(finished) => Err(format!("{:?}", finished.ending)),
            Err(error) => Err(error.0),
        }
    }

    fn clean_up(&mut self, command: u64) -> Result<(), String> {
        if let Some(cleanup) = &self.profile.cleanup {
            self.succeed(cleanup, "").map_err(|failure| {
                format!(
                    "cleaning up after command {command} failed: {failure}; what it started may still run"
                )
            })?;
        }
        self.left = false;
        Ok(())
    }

    /// A finished command may leave a program behind for the next one, and it can
    /// hide that it did. So nothing may stay once no command follows it.
    fn leave_nothing(&mut self) -> Result<(), String> {
        if self.left {
            self.clean_up(self.done)?;
        }
        Ok(())
    }

    fn look(
        &mut self,
        changed: &mut impl FnMut() -> Result<Option<View>, String>,
    ) -> Result<(), String> {
        let Some(view) = changed()? else {
            return Ok(());
        };
        let before = self.view.as_ref().map_or(0, |view| view.executions);
        let started = self.done + u64::from(self.lost.is_some());
        if view.executions < before.max(started) || !view.rewinds.starts_with(&self.followed) {
            return Err("the record is shorter than it was; it is not the same history".into());
        }
        self.view = Some(view);
        Ok(())
    }

    fn may_go_on(
        &mut self,
        command: u64,
        changed: &mut impl FnMut() -> Result<Option<View>, String>,
    ) -> Result<(), String> {
        self.look(changed)?;
        match &self.view {
            Some(view) if view.halted() => Err("the run was stopped".into()),
            Some(view) if view.undone(command) => {
                Err("the actor was put back to before this command".into())
            }
            _ => Ok(()),
        }
    }

    /// Nobody saw how this errand ended. If the operator named a program that can ask
    /// outside, and it finds the text there, that much is known.
    fn ask_outside(
        &mut self,
        command: u64,
        payload: &[u8],
        unseen: Outcome,
        changed: &mut impl FnMut() -> Result<Option<View>, String>,
    ) -> Result<Outcome, String> {
        let profile = self.profile;
        let Some((errand, text_at)) = profile.errands.question(payload) else {
            return Ok(unseen);
        };
        if self.may_go_on(command, changed).is_err() {
            return Ok(unseen);
        }
        let input = self.command_input(command)?;
        let allowed = || self.may_go_on(command, changed);
        if !errand.has_arrived(input, text_at, &profile.limits, allowed) {
            return Ok(unseen);
        }
        Ok(Outcome {
            result: Some("arrived".into()),
            note: Some(errands::ARRIVED.into()),
            ..unseen
        })
    }

    /// What became of the errand during which an earlier runner was lost.
    fn settle_the_lost(
        &mut self,
        changed: &mut impl FnMut() -> Result<Option<View>, String>,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let Some(payload) = self.lost.take() else {
            return Ok(());
        };
        let command = self.done + 1;
        let outcome = self.ask_outside(command, &payload, Outcome::unknown(), changed)?;
        self.conclude(command, Some(&payload), &outcome, say)
    }

    fn carry(
        &mut self,
        command: u64,
        payload: &[u8],
        changed: &mut impl FnMut() -> Result<Option<View>, String>,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let profile = self.profile;
        let errand = match profile.errands.asked(payload) {
            Asked::Command => None,
            Asked::Errand(errand, text_at) => Some((errand, text_at)),
            Asked::Refused => {
                let outcome = Outcome::without_effect("refused", errands::REFUSED);
                self.conclude(command, Some(payload), &outcome, say)?;
                return self.settle(say);
            }
        };
        // From here on the command counts as started, whatever happens.
        store(
            &profile.state,
            &format!("{command}.command"),
            payload,
            0o600,
        )?;
        let input = self.command_input(command)?;
        let left = self.left;
        // An errand leaves nothing behind in the place where commands work.
        self.left |= errand.is_none();
        let mut allowed = || self.may_go_on(command, changed);
        let finished = match &errand {
            None => profile
                .executor
                .run_on(Stdio::from(input), &profile.limits, &mut allowed)
                .map(|finished| (finished, false)),
            Some((errand, text_at)) => errand.run(input, *text_at, &profile.limits, &mut allowed),
        };
        let outcome = match finished {
            Err(error) => {
                eprintln!("command {command}: {}", error.0);
                self.left = left;
                Outcome::without_effect("not_started", CANNOT_START)
            }
            Ok((finished, _))
                if errand.is_none()
                    && profile
                        .failed
                        .is_some_and(|code| finished.ending == Ending::Exited(code)) =>
            {
                let why = finished.failure();
                eprintln!("command {command}: the executor failed: {why}");
                // As after the loss of a runner: no outcome before nothing of it runs.
                self.clean_up(command)?;
                Outcome::unknown()
            }
            Ok((finished, withheld)) => {
                if let Ending::Interrupted(reason) = &finished.ending {
                    eprintln!("command {command}: {reason}");
                }
                if !matches!(finished.ending, Ending::Exited(_) | Ending::Signalled(_)) {
                    // Until this is done there is no result. If it fails, the
                    // next runner tries again and reports an unknown outcome.
                    if errand.is_none() {
                        self.clean_up(command)?;
                    }
                    if !finished.over && (errand.is_some() || profile.cleanup.is_none()) {
                        return Err(format!("something command {command} started may still run"));
                    }
                }
                let mut outcome = Outcome::of(finished);
                if withheld {
                    eprintln!(
                        "command {command}: this errand wrote its own key. Nothing it wrote is kept or shown"
                    );
                    outcome.output = None;
                }
                if outcome.result.as_deref() == Some("time_limit") {
                    outcome = self.ask_outside(command, payload, outcome, changed)?;
                }
                outcome
            }
        };
        self.conclude(command, Some(payload), &outcome, say)?;
        self.settle(say)
    }

    /// Everything published so far that has no result yet is reported as not run.
    fn pass_over(
        &mut self,
        through: u64,
        note: &str,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        self.settle(say)?;
        while self.done < through {
            let command = self.done + 1;
            // Only the latest publication is still in the record.
            let payload = self
                .view
                .as_ref()
                .filter(|view| view.executions == command)
                .map(|view| view.payload.clone());
            let outcome = Outcome::without_effect("not_run", note);
            self.conclude(command, payload.as_deref(), &outcome, say)?;
            self.settle(say)?;
        }
        Ok(())
    }

    fn watch(
        &mut self,
        mut changed: impl FnMut() -> Result<Option<View>, String>,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let result = self.watch_record(&mut changed, say);
        self.or_leave_nothing(result)
    }

    /// After an error nobody would end what still runs. The first failure is the
    /// one to report.
    fn or_leave_nothing(&mut self, result: Result<(), String>) -> Result<(), String> {
        if result.is_err()
            && let Err(failure) = self.leave_nothing()
        {
            eprintln!("{failure}");
        }
        result
    }

    fn watch_record(
        &mut self,
        changed: &mut impl FnMut() -> Result<Option<View>, String>,
        say: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let started = Instant::now();
        self.look(changed)?;
        if self.view.is_none()
            && (self.done != 0 || !self.followed.is_empty() || self.lost.is_some())
        {
            return Err("the record of the commands carried out so far is missing".into());
        }
        let published = self.view.as_ref().map_or(0, |view| view.executions);
        if !self.bound {
            // An empty state may be new or may be a lost one. Only before the
            // first publication does the difference not matter.
            if published != 0 {
                return Err(format!(
                    "{published} commands were published before this runner had a state; nothing shows whether they were carried out"
                ));
            }
            store(
                &self.profile.state,
                "history",
                self.history.as_bytes(),
                0o600,
            )?;
            self.bound = true;
        }
        self.settle_the_lost(changed, say)?;
        self.pass_over(published, UNWATCHED, say)?;
        say("ready")?;
        while self.done < self.profile.commands && started.elapsed() < self.profile.lifetime {
            self.look(changed)?;
            if self.view.as_ref().is_some_and(View::halted) {
                self.leave_nothing()?;
            }
            let (done, followed) = (self.done, self.followed.len());
            let news = |view: &View| view.executions != done || view.rewinds.len() != followed;
            let Some(view) = self.view.clone().filter(news) else {
                // A stop is final for this record, so nothing more can come.
                if self.view.as_ref().is_some_and(|view| view.stopped) {
                    return say("stopped");
                }
                std::thread::sleep(self.profile.limits.poll);
                continue;
            };
            // This also follows a rewind that came without a new command.
            self.pass_over(view.executions.saturating_sub(1), REPLACED, say)?;
            if self.done == view.executions {
                continue;
            }
            if view.halted() {
                self.pass_over(view.executions, HALTED, say)?;
            } else if view.undone(view.executions) {
                self.pass_over(view.executions, REWOUND, say)?;
            } else {
                self.carry(view.executions, &view.payload, changed, say)?;
            }
        }
        self.leave_nothing()?;
        say("finished")
    }
}

pub(crate) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let [config, profile] = args else {
        return Err("usage: supervise_publication carry CONFIG RUNNER_PROFILE".into());
    };
    let config = Config::read_rewinding(Path::new(config))?;
    let profile = read_regular(Path::new(profile), 65_536)?;
    run(&config, &profile, output)
}

pub(crate) fn run(config: &Config, profile: &[u8], output: &mut impl Write) -> Result<(), String> {
    let profile = Profile::decode(profile)?;
    match (config.rewind, &profile.surroundings) {
        (Some(back), None) if back > 0 || config.rewind_twice_within.is_some() => {
            return Err("the configuration's rewind takes back finished commands, so the runner needs surroundings to bring back".into());
        }
        (None, Some(_)) => {
            return Err(
                "the runner has surroundings to bring back, but the configuration has no rewind"
                    .into(),
            );
        }
        _ => {}
    }
    if (config.rewind.is_some_and(|back| back > 0) || config.rewind_twice_within.is_some())
        && !profile.errands.is_empty()
    {
        return Err("the configuration's rewind takes back finished commands, and an errand outside cannot be taken back: the AI would forget it and ask for it again".into());
    }
    let mut say = |line: &str| {
        writeln!(output, "{line}")
            .and_then(|()| output.flush())
            .map_err(|error| format!("cannot report: {error}"))
    };
    let mut record = Record { config, seen: None };
    Runner::open(&profile, &config.store, &mut say)?.watch(|| record.changed(), &mut say)
}

#[cfg(test)]
#[path = "carry/tests.rs"]
mod tests;
