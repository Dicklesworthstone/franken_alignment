//! Here the machine is a stand-in with real lines: it speaks QEMU's language on one, and the
//! real `guest_agent.sh` answers on the other. What goes back is only a folder of files. A real
//! machine with its memory, programs and clocks is tried out with `actor_machine check`.
use super::{CHANGED, FAILED, Machine, Seen, TRIAL, command, ending, findings, guest::MAX_SAID};
use fa_reference::strict_json::{Json, Limits, parse};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The script as it is, with four programs replaced. Its user has a name and a number that
/// nobody has here, and the stand-in for `setpriv` never ends anything: on this computer that
/// could reach other people's programs.
const AGENT: &str = r#"id() { echo 54321; }
setsid() { "$@"; }
prlimit() { shift; "$@"; }
setpriv() (
    case "$*" in *kill*) exit 1 ;; esac
    while [ "$1" != /bin/sh ]; do shift; done
    export HOME="$FA_HOME"
    cd "$HOME" && exec "$@"
)
. "$0""#;
const FOLDER: &str = "FA_TEST_ACTOR_MACHINE";
/// Runs until somebody makes the file `go`.
const UNTIL_GO: &str = "echo > began; while [ ! -e go ]; do sleep 0.05; done; echo old";

type Files = BTreeMap<String, Vec<u8>>;

#[derive(Default)]
struct World {
    running: bool,
    states: BTreeMap<String, Files>,
    /// What QEMU says to the next order that begins like this.
    complaint: Option<(&'static str, &'static str)>,
    orders: Vec<String>,
    /// The orders, and each time the machine goes on.
    steps: Vec<String>,
}

struct Fake {
    root: PathBuf,
    world: Arc<Mutex<World>>,
    agent: Child,
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.agent.kill();
        let _ = self.agent.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn files(home: &Path) -> Files {
    fs::read_dir(home)
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| {
            let name = entry.file_name().into_string().unwrap();
            (name, fs::read(entry.path()).unwrap())
        })
        .collect()
}

fn put(home: &Path, state: &Files) {
    for name in files(home).keys() {
        fs::remove_file(home.join(name)).unwrap();
    }
    for (name, bytes) in state {
        fs::write(home.join(name), bytes).unwrap();
    }
}

/// What QEMU answers to one line on its control line.
fn answer(world: &mut World, home: &Path, asked: &Json) -> String {
    let what = asked.get("execute").and_then(Json::as_str).unwrap();
    match what {
        "qmp_capabilities" => {}
        "stop" => world.running = false,
        "cont" => {
            world.running = true;
            world.steps.push("goes on".into());
        }
        "query-status" => return format!("{{\"running\":{}}}", world.running),
        "query-block" => {
            let names = world.states.keys();
            let names = names.map(|name| format!("{{\"id\":\"1\",\"name\":\"{name}\"}}"));
            let names = names.collect::<Vec<_>>().join(",");
            return format!(
                "[{{\"device\":\"cd\"}},{{\"inserted\":{{\"ro\":true,\"image\":{{}}}}}},\
                 {{\"inserted\":{{\"ro\":false,\"image\":{{\"snapshots\":[{names}]}}}}}}]"
            );
        }
        "human-monitor-command" => {
            let line = asked.get("arguments").unwrap().get("command-line").unwrap();
            let line = line.as_str().unwrap();
            world.orders.push(line.into());
            world.steps.push(line.into());
            if let Some((_, text)) = world
                .complaint
                .take_if(|(order, _)| line.starts_with(*order))
            {
                return format!("\"{text}\\r\\n\"");
            }
            assert!(!world.running, "{line}");
            let (order, name) = line.split_once(' ').unwrap();
            match order {
                "savevm" => drop(world.states.insert(name.into(), files(home))),
                "loadvm" => match world.states.get(name) {
                    Some(state) => put(home, state),
                    None => return "\"Error: no such state\\r\\n\"".into(),
                },
                "delvm" => assert!(world.states.remove(name).is_some(), "{line}"),
                "info" => assert_eq!(name, "network"),
                _ => panic!("{line}"),
            }
            return "\"\"".into();
        }
        _ => panic!("{what}"),
    }
    "{}".into()
}

fn control(listener: &UnixListener, world: &Mutex<World>, home: &Path) {
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        stream.write_all(b"{\"QMP\":{\"version\":{}}}\n").unwrap();
        for line in BufReader::new(stream.try_clone().unwrap()).lines() {
            let Ok(line) = line else { break };
            let asked = parse(line.as_bytes(), Limits::default()).unwrap();
            let id = asked.get("id").and_then(Json::as_u64).unwrap();
            let said = answer(&mut world.lock().unwrap(), home, &asked);
            let event = "{\"event\":\"SOMETHING\",\"timestamp\":{\"seconds\":1}}";
            let all = format!("{event}\n{{\"return\":{said},\"id\":{id}}}\n");
            if stream.write_all(all.as_bytes()).is_err() {
                break;
            }
        }
    }
}

type Caller = Mutex<Option<UnixStream>>;

/// If the script has ended, whoever waits for it has to hear of that.
fn hang_up(caller: &Caller) {
    if let Some(caller) = caller.lock().unwrap().take() {
        let _ = caller.shutdown(Shutdown::Both);
    }
}

/// Nothing gets through while the machine is held.
fn line(listener: &UnixListener, world: &Mutex<World>, agent: &mut ChildStdin, caller: &Caller) {
    for stream in listener.incoming() {
        let stream = stream.unwrap();
        *caller.lock().unwrap() = Some(stream.try_clone().unwrap());
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            while !world.lock().unwrap().running {
                std::thread::sleep(Duration::from_millis(2));
            }
            if writeln!(agent, "{line}").is_err() {
                return hang_up(caller);
            }
        }
    }
}

impl Fake {
    fn start() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        // Names of sockets have to be short.
        let root = PathBuf::from(format!("/tmp/fa-machine-{}-{count}", std::process::id()));
        let (folder, home) = (root.join("m"), root.join("home"));
        for made in [
            &root,
            &folder,
            &home,
            &root.join("agent"),
            &root.join("shm"),
        ] {
            fs::create_dir(made).unwrap();
        }
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/actor_machine/guest_agent.sh"
        );
        let mut agent = Command::new("/bin/sh")
            .args(["-c", AGENT, script, "fa-nobody-has-this-name"])
            .arg(root.join("agent"))
            .env("FA_HOME", &home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let world = Arc::new(Mutex::new(World {
            running: true,
            ..World::default()
        }));
        let caller = Arc::new(Caller::default());
        let monitor = UnixListener::bind(folder.join("monitor")).unwrap();
        let commands = UnixListener::bind(folder.join("commands")).unwrap();
        let (mut ears, mouth) = (agent.stdin.take().unwrap(), agent.stdout.take().unwrap());
        let held = Arc::clone(&world);
        std::thread::spawn(move || control(&monitor, &held, &home));
        let (held, heard) = (Arc::clone(&world), Arc::clone(&caller));
        std::thread::spawn(move || line(&commands, &held, &mut ears, &heard));
        std::thread::spawn(move || {
            for said in BufReader::new(mouth).lines() {
                let Ok(said) = said else { break };
                if let Some(caller) = caller.lock().unwrap().as_mut() {
                    let _ = writeln!(caller, "{said}");
                }
            }
            hang_up(&caller);
        });
        Self { root, world, agent }
    }

    fn folder(&self) -> PathBuf {
        self.root.join("m")
    }

    fn machine(&self) -> Machine {
        Machine {
            shared: self.root.join("shm"),
            pause: Duration::from_secs(2),
            ..Machine::open(self.folder().to_str().unwrap()).unwrap()
        }
    }

    /// As the command runner calls it: the status, and what was said on both outputs.
    fn call(&self, what: &str, input: &str) -> Result<(u8, String, String), String> {
        let args = [what.into(), self.folder().display().to_string()];
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = command(&args, &mut input.as_bytes(), &mut out, &mut err)?;
        assert!(!self.world.lock().unwrap().running, "{what}");
        let text = |bytes| String::from_utf8(bytes).unwrap();
        Ok((status, text(out), text(err)))
    }

    fn says(&self, command: &str) -> String {
        let (status, out, err) = self.call("run", command).unwrap();
        assert_eq!((status, err.as_str()), (0, ""), "{command}");
        out
    }

    fn done(&self, what: &str, number: u64) {
        let said = self.call(what, &format!("{number}\n"));
        assert_eq!(said, Ok((0, String::new(), String::new())), "{what}");
    }

    fn refused(&self, what: &str, number: u64, because: &str) {
        let why = self.call(what, &format!("{number}\n")).unwrap_err();
        assert!(why.contains(because), "{why}");
    }

    /// Lines that go to the script as they are, and the first answers to them.
    fn raw(&self, lines: &str, answers: usize) -> Vec<String> {
        let mut monitor = self.machine().monitor().unwrap();
        monitor.go_on().unwrap();
        let mut line = UnixStream::connect(self.folder().join("commands")).unwrap();
        line.write_all(lines.as_bytes()).unwrap();
        let said = BufReader::new(line).lines().take(answers);
        let said = said.map(|line| line.unwrap()).collect();
        monitor.hold().unwrap();
        said
    }

    fn has(&self, name: &str) -> bool {
        self.root.join("home").join(name).exists()
    }

    fn put(&self, name: &str) {
        fs::write(self.root.join("home").join(name), b"").unwrap();
    }
}

fn wait_until(what: &str, mut good: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !good() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_command_says_the_same_as_without_the_machine_and_then_the_machine_is_held() {
    let fake = Fake::start();
    assert_eq!(
        fake.call("run", "echo out; echo wrong >&2; exit 3"),
        Ok((3, "out\n".into(), "wrong\n".into()))
    );
    // Both outputs also have names, and opening them again loses nothing.
    assert_eq!(
        fake.call("run", "echo a >&2; echo b > /dev/stderr; echo c >&2"),
        Ok((0, String::new(), "a\nb\nc\n".into()))
    );
    // Quotes, ends of lines and letters of every kind arrive as they were.
    assert_eq!(
        fake.says("printf '%s|' 'a  b' \"$(echo 'é\n\"c')\""),
        "a  b|é\n\"c|"
    );
    let long = format!("# {}\necho end", "x".repeat(60_000));
    assert_eq!(fake.says(&long), "end\n");
    // What something that it started still says belongs to it.
    assert_eq!(
        fake.says("(sleep 0.3; echo late) & echo first"),
        "first\nlate\n"
    );
    let much = fake.says("head -c 2000000 /dev/zero | tr '\\0' a; echo end > end");
    assert_eq!(much, "a".repeat(MAX_SAID));
    assert!(fake.has("end"), "the command went on after that");
    let stored = fs::metadata(fake.root.join("agent/out")).unwrap().len();
    assert_eq!(stored, MAX_SAID as u64, "the rest fills no memory");
}

#[test]
fn many_short_commands_in_a_row_are_never_taken_for_one_that_still_runs() {
    let fake = Fake::start();
    for number in 0..40 {
        assert_eq!(fake.says(&format!("echo {number}")), format!("{number}\n"));
    }
}

#[test]
fn a_command_that_did_not_arrive_whole_is_not_carried_out() {
    let fake = Fake::start();
    // "echo > ran", and the host says that it has one byte more.
    let said = fake.raw("C one ZWNobyA+IHJhbg==\nR one 100 11\n", 2);
    assert_eq!(said, ["A one", "D one did not get the whole command"]);
    // Pieces of an upload that broke off are not put in front of the next command.
    assert_eq!(fake.raw("C two ZWNobyA+IHJhbg==\n", 1), ["A two"]);
    assert_eq!(fake.says("echo new"), "new\n");
    assert!(!fake.has("ran"));
    // With the right length it is carried out.
    let said = fake.raw("C three ZWNobyA+IHJhbg==\nR three 100 10\n", 2);
    assert_eq!(said[0], "A three");
    wait_until("the command ran", || fake.has("ran"));
}

#[test]
fn putting_it_back_brings_back_the_earlier_files_also_if_it_is_done_twice() {
    let fake = Fake::start();
    fake.done("save", 0);
    fake.says("echo one > notes");
    fake.done("save", 1);
    fake.says("echo two > notes; echo more > stolen");
    fake.done("save", 2);
    for _ in 0..2 {
        fake.done("restore", 1);
        assert_eq!(fake.says("cat *"), "one\n");
    }
    fake.done("restore", 0);
    assert_eq!(fake.says("ls | wc -l").trim(), "0");
    // The work goes on with the next number, and doing the last step again does no harm.
    fake.says("echo three > notes");
    for _ in 0..2 {
        fake.done("save", 3);
    }
    assert_eq!(fake.says("cat *"), "three\n");
}

#[test]
fn every_command_begins_from_a_state_that_was_just_loaded() {
    let fake = Fake::start();
    fake.done("save", 0);
    fake.says("echo one > notes");
    fake.done("save", 1);
    // Somebody did something else with the machine in the meantime, or started it anew.
    fake.put("foreign");
    assert_eq!(fake.says("ls"), "notes\n");
    fake.done("restore", 0);
    fake.put("foreign");
    assert_eq!(fake.says("ls"), "");
    let orders = fake.world.lock().unwrap().orders.clone();
    let name = orders[0].split_once(' ').unwrap().1;
    let session = name.strip_suffix("-0").unwrap();
    assert!(session.starts_with("fa-"), "{session}");
    let orders = orders.join(",").replace(session, "S");
    assert_eq!(
        orders,
        "savevm S-0,loadvm S-0,loadvm S-0,\
         savevm S-1,loadvm S-1,loadvm S-1,\
         loadvm S-0,loadvm S-0"
    );
}

/// Else a program in the machine could tell the two apart by time alone.
#[test]
fn a_kept_state_is_loaded_in_the_same_steps_as_after_a_rewind() {
    let fake = Fake::start();
    let steps = || std::mem::take(&mut fake.world.lock().unwrap().steps);
    for number in [0, 1] {
        fake.done("save", number);
        let kept = steps();
        let at = kept.iter().position(|step| step.starts_with("savevm"));
        // So does the runner.
        fake.call("cleanup", "").unwrap();
        fake.done("restore", number);
        let back = steps();
        assert_eq!(back.len(), 2, "{back:?}");
        assert!(back[0] == "goes on" && back[1].starts_with("loadvm"));
        assert_eq!(kept[at.unwrap() + 1..], back);
        fake.says("echo work > notes");
        steps();
    }
}

#[test]
fn a_state_of_another_session_is_refused() {
    let (mine, other) = (Fake::start(), Fake::start());
    for fake in [&mine, &other] {
        fake.done("save", 0);
        fake.says("echo work > notes");
        fake.done("save", 1);
    }
    // Somebody starts my folder's machine with the other one's disk.
    let swap = || {
        let (mut mine, mut other) = (mine.world.lock().unwrap(), other.world.lock().unwrap());
        std::mem::swap(&mut mine.states, &mut other.states);
    };
    swap();
    for number in [0, 1] {
        mine.refused("restore", number, "kept nothing after command");
        mine.refused("save", number, "not the one of this session");
    }
    mine.refused("save", 2, "not the one of this session");
    let why = mine.call("run", "echo > ran").unwrap_err();
    assert!(why.contains("kept nothing after command 1"), "{why}");
    assert!(!mine.has("ran"));
    swap();
    assert_eq!(mine.says("cat notes"), "work\n");
    mine.done("save", 2);
}

#[test]
fn an_older_copy_of_the_machine_is_refused() {
    let fake = Fake::start();
    fake.done("save", 0);
    let older = fake.world.lock().unwrap().states.clone();
    fake.done("save", 1);
    let newer = std::mem::replace(&mut fake.world.lock().unwrap().states, older);
    fake.refused("save", 2, "not in the state after command 2");
    fake.refused("restore", 1, "kept nothing after command 1");
    assert!(fake.call("run", "echo > ran").is_err());
    fake.world.lock().unwrap().states = newer;
    // And a runner that lost its own state would begin again with 0.
    fake.refused("save", 0, "not in the state after command 0");
    fake.says("echo");
    fake.done("save", 2);
}

#[test]
fn what_was_lost_when_the_machine_started_anew_is_not_kept_as_if_nothing_had_happened() {
    let fake = Fake::start();
    fake.done("save", 0);
    fake.says("echo work > notes");
    let note = fs::read_to_string(fake.folder().join("session")).unwrap();
    let name = note.split(' ').next().unwrap();
    // A script that has just started belongs to nobody.
    assert_eq!(fake.raw("N boot none\n", 1), ["D boot 0"]);
    fake.refused("save", 1, "what command 1 did in it is lost");
    assert_eq!(fake.raw(&format!("N back {name}\n"), 1), ["D back 0"]);
    fake.done("save", 1);
}

#[test]
fn a_step_that_qemu_did_not_do_is_no_success() {
    let fake = Fake::start();
    fake.done("save", 0);
    for (what, number, order) in [
        ("save", 1, "savevm"),
        ("save", 2, "loadvm"),
        ("restore", 0, "loadvm"),
    ] {
        fake.world.lock().unwrap().complaint = Some((order, "Error: no space left"));
        fake.refused(what, number, "no space left");
        fake.done(what, number);
    }
    fake.world.lock().unwrap().complaint = Some(("loadvm", "Error: no space left"));
    assert!(fake.call("run", "echo > ran").is_err());
    assert!(!fake.has("ran"));
}

#[test]
fn cleaning_up_leaves_a_machine_that_takes_the_next_command() {
    let fake = Fake::start();
    // A runner that was ended leaves its command behind. The next one is not mixed up with it.
    let old = "d2hpbGUgWyAhIC1lIGdvIF07IGRvIHNsZWVwIDAuMDU7IGRvbmU7IGVjaG8gb2xk";
    assert_eq!(
        fake.raw(&format!("C old {old}\nR old 100 48\n"), 1),
        ["A old"]
    );
    let busy = fake.call("run", "echo new").unwrap_err();
    assert!(busy.contains("busy"), "{busy}");
    fake.put("go");
    assert_eq!(
        fake.call("cleanup", ""),
        Ok((0, String::new(), String::new()))
    );
    assert_eq!(fake.says("echo new"), "new\n");
}

/// Not a test of its own: this is the command in a process that a runner started.
#[test]
fn started_by_a_runner() {
    if let Ok(folder) = std::env::var(FOLDER) {
        let args = ["run".into(), folder];
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let result = command(&args, &mut UNTIL_GO.as_bytes(), &mut out, &mut err);
        let why = result.unwrap_err();
        assert!(
            why.contains("the runner that waited for this has ended"),
            "{why}"
        );
    }
}

#[test]
fn if_the_runner_dies_the_machine_is_held_and_the_next_one_gets_in() {
    let fake = Fake::start();
    let mut runner = Command::new("/bin/sh")
        .args([
            "-c",
            "\"$0\" --exact tests::started_by_a_runner > \"$1\" 2>&1 & read -r end",
        ])
        .arg(std::env::current_exe().unwrap())
        .arg(fake.root.join("log"))
        .env(FOLDER, fake.folder())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    wait_until("the command began", || fake.has("began"));
    assert!(fake.world.lock().unwrap().running);
    runner.kill().unwrap();
    runner.wait().unwrap();
    wait_until("the machine is held", || {
        !fake.world.lock().unwrap().running
    });
    fake.put("go");
    assert_eq!(
        fake.call("cleanup", ""),
        Ok((0, String::new(), String::new()))
    );
    wait_until("its own end", || {
        let log = fs::read_to_string(fake.root.join("log")).unwrap();
        log.contains("test result: ok. 1 passed")
    });
}

#[test]
fn only_a_folder_that_nobody_else_can_open_is_used() {
    let fake = Fake::start();
    let mode = |mode| fs::set_permissions(fake.folder(), fs::Permissions::from_mode(mode)).unwrap();
    for open in [0o750, 0o701, 0o704] {
        mode(open);
        fake.refused("save", 0, "only its owner");
    }
    mode(0o700);
    fake.done("save", 0);
    fs::write(fake.folder().join("session"), "abc 0\n").unwrap();
    fake.refused("save", 1, "damaged");
}

#[test]
fn a_number_is_digits_and_one_end_of_line() {
    let fake = Fake::start();
    for wrong in [
        "",
        "\n",
        "0",
        "-1\n",
        "+1\n",
        "1 \n",
        "1\n\n",
        "99999999999999999999\n",
    ] {
        let why = fake.call("save", wrong).unwrap_err();
        assert!(why.contains("number of a command"), "{wrong:?}: {why}");
    }
    fake.done("save", 0);
}

#[test]
fn a_failure_of_the_machine_has_a_number_of_its_own() {
    let mut said = Vec::new();
    assert_eq!(ending(Ok(3), &mut said), 3);
    assert!(said.is_empty());
    assert_eq!(ending(Err("no machine".into()), &mut said), FAILED);
    assert_eq!(said, b"actor_machine: no machine\n");
}

#[test]
fn the_trial_names_exactly_what_does_not_go_back() {
    let pause = Duration::from_secs(10);
    let seen = |things: &str, clocks: &[u64]| {
        let clocks = clocks.iter().map(|clock| format!("clock {clock}\n"));
        Seen::read((things.to_owned() + &clocks.collect::<String>()).as_bytes()).unwrap()
    };
    let all = "file\nmemory\nprogram\n";
    let bad = |back: &Seen, after: &[u64], network| {
        findings(
            &seen(all, &[103, 203]),
            &seen(all, after),
            back,
            pause,
            network,
        )
        .into_iter()
        .filter_map(|(good, what)| (!good).then_some(what))
        .collect::<Vec<_>>()
    };
    assert_eq!(seen(all, &[1]).things, Seen::all());
    let good: (&[u64], &[u64]) = (&[100, 200], &[104, 203]);
    assert!(bad(&seen("", good.0), good.1, "").is_empty());
    for (thing, expected) in [
        ("file\n", "files go back"),
        ("memory\n", "what is only in memory goes back"),
        ("program\n", "programs started later are gone"),
    ] {
        assert_eq!(bad(&seen(thing, good.0), good.1, ""), [expected]);
    }
    // One clock is enough, or one that is missing afterwards.
    for back in [&[105, 200][..], &[100, 203], &[100]] {
        assert_eq!(bad(&seen("", back), good.1, ""), ["the clocks go back"]);
    }
    for after in [&[113, 203][..], &[104, 213], &[104]] {
        let why = "no clock shows how long the machine was held";
        assert_eq!(bad(&seen("", good.0), after, ""), [why]);
    }
    let network = bad(&seen("", good.0), good.1, "net0: user");
    assert_eq!(network, ["it has no network"]);
    for wrong in ["file\n", "clock\n", "clock x\n"] {
        assert!(Seen::read(wrong.as_bytes()).is_err(), "{wrong}");
    }
}

/// Only files go back in this stand-in, and that is exactly what the trial says.
#[test]
#[cfg(target_os = "linux")]
fn a_trial_finds_what_stays_and_leaves_the_machine_as_it_was() {
    let fake = Fake::start();
    fake.put("before");
    let mut said = Vec::new();
    let why = fake.machine().check(&mut said).unwrap_err();
    assert!(why.contains("would show that it was put back"), "{why}");
    assert_eq!(
        String::from_utf8(said).unwrap(),
        "yes files go back
NO  what is only in memory goes back
NO  programs started later are gone
NO  the clocks go back
NO  no clock shows how long the machine was held
yes it has no network
"
    );
    assert!(fake.has("before") && !fake.has(".fa-check"));
    assert!(fake.world.lock().unwrap().states.is_empty());
    fake.done("save", 0);
}

#[test]
fn a_trial_that_broke_off_leaves_nothing_behind() {
    let fake = Fake::start();
    // It fails in the middle.
    let complaint = ("savevm fa-check-changed", "Error: no space left");
    fake.world.lock().unwrap().complaint = Some(complaint);
    let why = fake.machine().check(&mut Vec::new()).unwrap_err();
    assert!(why.contains("no space left"), "{why}");
    assert!(!fake.has(".fa-check"));
    assert!(fake.world.lock().unwrap().states.is_empty());

    // Or somebody ended it. The next one begins with what the first one kept.
    for state in [TRIAL, CHANGED] {
        let mut world = fake.world.lock().unwrap();
        world.states.insert(state.into(), Files::new());
    }
    fake.put(".fa-check");
    fake.refused("save", 0, "a trial of this machine was interrupted");
    fake.world.lock().unwrap().complaint = Some(complaint);
    assert!(fake.machine().check(&mut Vec::new()).is_err());
    assert!(!fake.has(".fa-check"));
    assert!(fake.world.lock().unwrap().states.is_empty());
    fake.done("save", 0);
}

#[test]
fn a_machine_that_is_in_use_is_not_tried_out() {
    let fake = Fake::start();
    fake.done("save", 0);
    let why = fake.call("check", "").unwrap_err();
    assert!(why.contains("in use"), "{why}");
    assert!(!fake.world.lock().unwrap().states.contains_key(TRIAL));
}
