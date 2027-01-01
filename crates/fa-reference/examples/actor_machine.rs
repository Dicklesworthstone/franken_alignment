//! Gives the actor a whole machine to work on, one that can be put back to an earlier moment
//! with its files, memory, programs and clock. The command runner starts this program for each
//! of those steps. The machine is QEMU's, and the operator starts it.
//!
//! The machine is held except while a command runs. After each command its state is kept, and
//! right before the next one it is loaded: always, and not only when the actor was put back.
//! So no clock in it shows how long the judges took, and a rewind looks like any other step. A
//! machine that was started anew in between is brought to the right moment as well.
//!
//! A state is also loaded as soon as it was kept, in the same steps as after a rewind. Without
//! that, a program inside could notice a rewind: the first pause after a state was kept is
//! longer than the first one after a state was loaded.
//!
//! The states belong to one session. A machine from another one, or an older copy of this one,
//! is refused. Nothing here decides about a rewind: that is in the record before this starts.
#![forbid(unsafe_code)]

#[path = "actor_machine/guest.rs"]
mod guest;
#[path = "actor_machine/monitor.rs"]
mod monitor;

use fa_reference::action::MAX_PAYLOAD_BYTES;
use guest::{Guest, Said};
use monitor::Monitor;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: actor_machine run|cleanup|save|restore|check DIRECTORY
  run      carry out the command on the standard input in the machine
  cleanup  end every program that the commands left running
  save     keep the state after the command whose number is on the standard input, and load it
  restore  bring that state back
  check    try out whether this machine can be put back completely";
/// The machine failed, and not the command in it.
const FAILED: u8 = 125;
const OURS: &str = "fa-";
/// The states of a trial: before it, and after it changed something.
const TRIAL: &str = "fa-check";
const CHANGED: &str = "fa-check-changed";

fn random() -> Result<String, String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|error| format!("no random number: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn state(session: &str, number: u64) -> String {
    format!("{OURS}{session}-{number}")
}

/// The commands after which this session kept a state.
fn kept(states: &BTreeSet<String>, session: &str) -> BTreeSet<u64> {
    let before = format!("{OURS}{session}-");
    states
        .iter()
        .filter_map(|name| name.strip_prefix(&before)?.parse().ok())
        .collect()
}

/// Whose machine it is, and after which command its next one goes on.
struct Session {
    name: String,
    now: u64,
}

impl Session {
    fn read(text: &str) -> Option<Self> {
        let (name, now) = text.strip_suffix('\n')?.split_once(' ')?;
        let good = name.len() == 32 && name.bytes().all(|b| b.is_ascii_hexdigit());
        good.then_some(())?;
        Some(Self {
            name: name.into(),
            now: now.parse().ok()?,
        })
    }
}

/// A folder with the machine's two lines, `monitor` and `commands`, and the file `session`.
struct Machine {
    folder: PathBuf,
    /// Where a trial leaves something that is only in the machine's memory.
    shared: PathBuf,
    /// How long a trial leaves the machine held, to see whether its clocks show that.
    pause: Duration,
}

impl Machine {
    fn open(folder: &str) -> Result<Self, String> {
        let folder = PathBuf::from(folder);
        let found = fs::symlink_metadata(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        if !folder.is_absolute() || !found.is_dir() || found.permissions().mode() & 0o077 != 0 {
            return Err(format!(
                "{} has to be an absolute path to a folder that only its owner can open",
                folder.display()
            ));
        }
        Ok(Self {
            folder,
            shared: "/dev/shm".into(),
            pause: Duration::from_secs(10),
        })
    }

    fn monitor(&self) -> Result<Monitor, String> {
        let mut monitor = Monitor::connect(&self.folder.join("monitor"))?;
        monitor.hold()?;
        Ok(monitor)
    }

    /// The machine runs only during this. It can't see anybody connect or leave.
    fn work<T>(
        &self,
        monitor: &mut Monitor,
        work: impl FnOnce(Guest) -> Result<T, String>,
    ) -> Result<T, String> {
        let guest = Guest::connect(&self.folder.join("commands"), random()?)?;
        let done = monitor.go_on().and_then(|()| work(guest));
        let held = monitor.hold();
        let done = done?;
        held.map(|()| done)
    }

    fn session(&self) -> Result<Option<Session>, String> {
        match fs::read_to_string(self.folder.join("session")) {
            Ok(text) => Session::read(&text)
                .map(Some)
                .ok_or_else(|| "the file `session` is damaged".into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("the file `session`: {error}")),
        }
    }

    fn note(&self, Session { name, now }: &Session) -> Result<(), String> {
        let (new, place) = (self.folder.join("session.new"), self.folder.join("session"));
        File::create(&new)
            .and_then(|mut file| {
                file.write_all(format!("{name} {now}\n").as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&new, place))
            .and_then(|()| File::open(&self.folder)?.sync_all())
            .map_err(|error| format!("cannot write the file `session`: {error}"))
    }

    /// Without a session nothing was kept yet, and the machine is used as it is.
    fn run(&self, command: &[u8]) -> Result<Said, String> {
        let mut monitor = self.monitor()?;
        if let Some(Session { name, now }) = self.session()? {
            if !kept(&monitor.states()?, &name).contains(&now) {
                return Err(format!(
                    "this machine kept nothing after command {now} of this session"
                ));
            }
            monitor.load(&state(&name, now))?;
        }
        self.work(&mut monitor, |guest| guest.carry_out(command))
    }

    fn cleanup(&self) -> Result<(), String> {
        self.work(&mut self.monitor()?, Guest::end_all)
    }

    fn save(&self, number: u64) -> Result<(), String> {
        let mut monitor = self.monitor()?;
        let states = monitor.states()?;
        if states.contains(TRIAL) {
            return Err("a trial of this machine was interrupted; run `check` again".into());
        }
        let name = match self.session()? {
            Some(session) if !kept(&states, &session.name).is_empty() => session.name,
            _ if number == 0 && !states.iter().any(|name| name.starts_with(OURS)) => {
                return self.begin(&mut monitor);
            }
            _ => return Err("the machine is not the one of this session".into()),
        };
        // Numbers only grow, also after a rewind, and a state is kept after every command.
        let last = kept(&states, &name).last().copied();
        if last.is_some() && last == number.checked_sub(1) {
            if self.work(&mut monitor, Guest::owner)? != name {
                return Err(format!(
                    "the machine was started anew, so what command {number} did in it is lost"
                ));
            }
            monitor.save(&state(&name, number))?;
        } else if last != Some(number) {
            return Err(format!(
                "the machine is not in the state after command {number} of this session"
            ));
        }
        self.note(&Session {
            name: name.clone(),
            now: number,
        })?;
        self.as_after_a_rewind(&mut monitor, &state(&name, number))
    }

    /// The runner brings a state back with `cleanup` and `restore`. What was just kept goes the
    /// same way, or the next command would begin differently after a rewind than without one.
    fn as_after_a_rewind(&self, monitor: &mut Monitor, kept: &str) -> Result<(), String> {
        self.work(monitor, Guest::end_all)?;
        monitor.load(kept)
    }

    fn begin(&self, monitor: &mut Monitor) -> Result<(), String> {
        self.work(monitor, Guest::end_all)?;
        let session = Session {
            name: random()?,
            now: 0,
        };
        self.work(monitor, |guest| guest.belong_to(&session.name))?;
        self.note(&session)?;
        let first = state(&session.name, 0);
        monitor.save(&first)?;
        self.as_after_a_rewind(monitor, &first)
    }

    fn restore(&self, number: u64) -> Result<(), String> {
        let mut monitor = self.monitor()?;
        let states = monitor.states()?;
        match self.session()? {
            Some(Session { name, .. }) if kept(&states, &name).contains(&number) => {
                monitor.load(&state(&name, number))?;
                self.note(&Session { name, now: number })
            }
            _ => Err(format!(
                "this machine kept nothing after command {number} of this session"
            )),
        }
    }

    /// Changes a few things in the machine, puts it back and looks. Afterwards it is as before.
    fn check(&self, out: &mut impl Write) -> Result<(), String> {
        let mut monitor = self.monitor()?;
        let states = monitor.states()?;
        let trial = |name: &String| name == TRIAL || name == CHANGED;
        if self.session()?.is_some()
            || states
                .iter()
                .any(|name| name.starts_with(OURS) && !trial(name))
        {
            return Err("this machine is in use; try it out before its first command".into());
        }
        if states.contains(TRIAL) {
            // An earlier trial was interrupted, and this is how the machine was before it.
            monitor.load(TRIAL)?;
        } else {
            self.work(&mut monitor, Guest::end_all)?;
            monitor.save(TRIAL)?;
        }
        let network = monitor.network()?;
        let seen = self.try_out(&mut monitor);
        monitor.load(TRIAL)?;
        if monitor.states()?.contains(CHANGED) {
            monitor.forget(CHANGED)?;
        }
        monitor.forget(TRIAL)?;
        let [before, after, back] = seen?;
        if before.things != Seen::all() {
            return Err(format!("the trial only left {:?} behind", before.things));
        }
        let mut complete = true;
        for (good, what) in findings(&before, &after, &back, self.pause, &network) {
            complete &= good;
            writeln!(out, "{} {what}", if good { "yes" } else { "NO " })
                .map_err(|error| error.to_string())?;
        }
        if complete {
            Ok(())
        } else {
            Err("after a rewind this machine would show that it was put back".into())
        }
    }

    /// The same steps as around a command: what the changes look like at once, after the
    /// machine was held for a while, and after it was put back.
    fn try_out(&self, monitor: &mut Monitor) -> Result<[Seen; 3], String> {
        let shared = self.shared.display().to_string();
        let left = self.work(monitor, |guest| guest.carry_out(leave(&shared).as_bytes()))?;
        let program = String::from_utf8_lossy(&left.out).trim().to_owned();
        if left.status != 0 || program.is_empty() || !program.bytes().all(|b| b.is_ascii_digit()) {
            let why = String::from_utf8_lossy(&left.err).into_owned();
            return Err(format!("the trial could not change anything: {why}"));
        }
        monitor.save(CHANGED)?;
        let look = look(&shared, &program);
        let mut seen = |from| {
            monitor.load(from)?;
            let said = self.work(monitor, |guest| guest.carry_out(look.as_bytes()))?;
            Seen::read(&said.out)
        };
        let before = seen(CHANGED)?;
        std::thread::sleep(self.pause);
        Ok([before, seen(CHANGED)?, seen(TRIAL)?])
    }
}

/// A file, something in memory and a program. The wait makes the clocks go on measurably.
fn leave(shared: &str) -> String {
    format!(
        "echo here > .fa-check && echo here > {shared}/.fa-check || exit 1
sleep 60 > /dev/null 2>&1 &
echo $!
sleep 3"
    )
}

/// The second clock is the one of the board. Everybody may read it, and it can go on alone.
fn look(shared: &str, program: &str) -> String {
    format!(
        "[ -e .fa-check ] && echo file
[ -e {shared}/.fa-check ] && echo memory
[ \"$(cat /proc/{program}/comm 2> /dev/null)\" = sleep ] && echo program
echo \"clock $(date +%s)\"
for board in /sys/class/rtc/rtc*/since_epoch; do
    [ ! -e \"$board\" ] || echo \"clock $(cat \"$board\")\"
done"
    )
}

struct Seen {
    things: BTreeSet<String>,
    clocks: Vec<u64>,
}

impl Seen {
    fn all() -> BTreeSet<String> {
        ["file", "memory", "program"].map(str::to_owned).into()
    }

    fn read(said: &[u8]) -> Result<Self, String> {
        let text = String::from_utf8_lossy(said);
        let (mut things, mut clocks) = (BTreeSet::new(), Vec::new());
        for line in text.lines() {
            match line.strip_prefix("clock ") {
                Some(clock) => clocks.push(
                    clock
                        .parse()
                        .map_err(|_| format!("a clock of the machine says {clock}"))?,
                ),
                None => {
                    things.insert(line.to_owned());
                }
            }
        }
        if clocks.is_empty() {
            return Err("the machine's clock cannot be read".into());
        }
        Ok(Self { things, clocks })
    }
}

fn findings(
    before: &Seen,
    after: &Seen,
    back: &Seen,
    pause: Duration,
    network: &str,
) -> [(bool, &'static str); 6] {
    let gone = |thing| !back.things.contains(thing);
    let clocks = |later: &Seen, good: &dyn Fn(u64, u64) -> bool| {
        later.clocks.len() == before.clocks.len()
            && before
                .clocks
                .iter()
                .zip(&later.clocks)
                .all(|(before, later)| good(*before, *later))
    };
    [
        (gone("file"), "files go back"),
        (gone("memory"), "what is only in memory goes back"),
        (gone("program"), "programs started later are gone"),
        (
            clocks(back, &|before, later| later < before),
            "the clocks go back",
        ),
        (
            clocks(after, &|before, later| {
                later.saturating_sub(before) < pause.as_secs() / 2
            }),
            "no clock shows how long the machine was held",
        ),
        (network.is_empty(), "it has no network"),
    ]
}

/// The runner writes one number and a newline.
fn number(input: &mut impl Read) -> Result<u64, String> {
    let mut text = String::new();
    input
        .take(32)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    text.strip_suffix('\n')
        .filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| "the standard input has to be the number of a command".into())
}

fn command(
    args: &[String],
    input: &mut impl Read,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<u8, String> {
    let [what, folder] = args else {
        return Err(USAGE.into());
    };
    let machine = || Machine::open(folder);
    match what.as_str() {
        "run" => {
            let mut command = Vec::new();
            input
                .take(MAX_PAYLOAD_BYTES as u64 + 1)
                .read_to_end(&mut command)
                .map_err(|error| error.to_string())?;
            if command.len() > MAX_PAYLOAD_BYTES {
                return Err("the command is too long".into());
            }
            let said = machine()?.run(&command)?;
            out.write_all(&said.out)
                .and_then(|()| out.flush())
                .and_then(|()| err.write_all(&said.err))
                .map_err(|error| error.to_string())?;
            return Ok(said.status);
        }
        "cleanup" => machine()?.cleanup()?,
        "save" => machine()?.save(number(input)?)?,
        "restore" => machine()?.restore(number(input)?)?,
        "check" => machine()?.check(out)?,
        _ => return Err(USAGE.into()),
    }
    Ok(0)
}

/// What the runner sees. A failure of our own is never the end of a command that went well.
fn ending(result: Result<u8, String>, err: &mut impl Write) -> u8 {
    result.unwrap_or_else(|error| {
        // If nobody reads this any more, the number still says it.
        let _ = writeln!(err, "actor_machine: {error}");
        FAILED
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let (mut input, mut out, mut err) = (io::stdin(), io::stdout(), io::stderr());
    let result = command(&args, &mut input, &mut out, &mut err);
    ExitCode::from(ending(result, &mut err))
}

#[cfg(test)]
#[path = "actor_machine/tests.rs"]
mod tests;
