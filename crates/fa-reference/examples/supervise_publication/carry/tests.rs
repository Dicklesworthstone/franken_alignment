//! Real programs and real files. The record is a script here; the actor loop's
//! tests run the same code on a real one and kill a real runner.
use super::*;
use crate::program::tests::shell_in;
use std::mem::ManuallyDrop;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::sync::atomic::{AtomicU64, Ordering};

#[path = "tests/errands.rs"]
mod errands;

static NEXT: AtomicU64 = AtomicU64::new(0);
const LONG: Duration = Duration::from_secs(60);
const RUNNER_ROOT: &str = "FA_TEST_CARRY_ROOT";
/// Kills the runner that started it, once, and lives on until it is let go, but
/// not for ever if the test is gone.
const OUTLIVE: &str = "if [ -e @/kill ]; then rm @/kill; kill -9 $PPID; i=0; until [ -e @/go ] || [ $i -gt 6000 ]; do sleep 0.01; i=$((i+1)); done; fi";

/// A runner's state, the returned results, and a directory where commands work.
struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        let place = Self(crate::test_directory::create(format!(
            "fa-carry-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        for (name, mode) in [("state", 0o700), ("returns", 0o755), ("work", 0o700)] {
            fs::DirBuilder::new()
                .mode(mode)
                .create(place.0.join(name))
                .unwrap();
        }
        place
    }

    fn profile(&self, commands: u64) -> Profile {
        Profile {
            state: self.0.join("state"),
            returns: self.0.join("returns"),
            executor: shell_in(&self.0.join("work"), &["-s"]),
            failed: None,
            cleanup: None,
            surroundings: None,
            errands: Errands::default(),
            commands,
            lifetime: LONG,
            limits: Limits {
                time: LONG,
                output: 64,
                poll: Duration::from_millis(2),
            },
        }
    }

    /// Keeps copies of the directory where commands work and logs what it did.
    fn with_surroundings(&self, commands: u64) -> Profile {
        let program = |text: &str| shell_in(&self.0, &["-c", text]);
        let restore = "read n && rm -rf work && cp -R saved-$n work && echo restore $n >> log";
        Profile {
            surroundings: Some(Surroundings {
                save: program(
                    "read n && rm -rf saved-$n && cp -R work saved-$n && echo save $n >> log",
                ),
                restore: program(&format!("{}; {restore}", self.outlive())),
            }),
            ..self.profile(commands)
        }
    }

    fn outlive(&self) -> String {
        OUTLIVE.replace('@', self.0.to_str().unwrap())
    }

    /// A runner in a process of its own, until something it starts kills it.
    fn watch_and_be_killed(&self, command: &str) {
        fs::write(self.0.join("command"), command).unwrap();
        fs::write(self.0.join("kill"), "").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "carry::tests::runner_process", "--nocapture"])
            .env(RUNNER_ROOT, &self.0)
            .status()
            .unwrap();
        assert_eq!(status.signal(), Some(9));
    }

    fn log(&self) -> String {
        fs::read_to_string(self.0.join("log")).unwrap_or_default()
    }

    fn effects(&self) -> String {
        fs::read_to_string(self.0.join("work/effects")).unwrap_or_default()
    }

    fn outcome(&self, command: u64, payload: &str) -> Outcome {
        let path = self.0.join(format!("returns/{command}.json"));
        returned(&fs::read(path).unwrap(), command, payload.as_bytes()).unwrap()
    }

    /// Run until the profile's last command, or until an error.
    fn watch(
        &self,
        profile: &Profile,
        changed: impl FnMut() -> Result<Option<View>, String>,
    ) -> (Vec<String>, Result<(), String>) {
        let mut lines = Vec::new();
        let mut say = |line: &str| {
            lines.push(line.to_owned());
            Ok(())
        };
        let result = Runner::open(profile, &self.0.join("store"), &mut say)
            .and_then(|mut runner| runner.watch(changed, &mut say));
        (lines, result)
    }

    /// A record that takes each next form once the file named with it is there.
    fn script(
        &self,
        steps: Vec<(&'static str, View)>,
    ) -> impl FnMut() -> Result<Option<View>, String> + use<> {
        let place = self.0.clone();
        let mut steps = steps.into_iter().peekable();
        move || {
            let next = steps.next_if(|(file, _)| place.join(file).exists());
            Ok(next.map(|(_, view)| view))
        }
    }

    /// A record that stood at `before` commands when the runner came. Each
    /// further command is published once the one before it has returned, which
    /// is what the actor loop does.
    fn published(
        &self,
        before: u64,
        commands: &[&str],
    ) -> impl FnMut() -> Result<Option<View>, String> + use<> {
        let returns = self.0.join("returns");
        let commands: Vec<String> = commands.iter().map(|&text| text.into()).collect();
        let mut next = before;
        move || {
            if next != before && !returns.join(format!("{}.json", next - 1)).exists() && next != 1 {
                return Ok(None);
            }
            let index = usize::try_from(next).unwrap();
            let payload = match index {
                0 => "initial",
                _ => match commands.get(index - 1) {
                    Some(command) => command.as_str(),
                    None => return Ok(None),
                },
            };
            let view = view(next, payload);
            next += 1;
            Ok(Some(view))
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("carry fixture cleanup: {error}");
        }
    }
}

fn view(executions: u64, payload: &str) -> View {
    View {
        executions,
        payload: payload.into(),
        stopped: false,
        suspended: false,
        rewinds: Vec::new(),
    }
}

/// The same record after request 8 was refused and the actor was put back.
fn rewound(executions: u64, payload: &str, kept: u64, through: u64) -> View {
    View {
        rewinds: vec![back(kept, through)],
        ..view(executions, payload)
    }
}

fn back(kept: u64, through: u64) -> FileRewind {
    FileRewind {
        operation: 8,
        kept,
        through,
        epoch: 5,
    }
}

fn text(outcome: &Outcome, index: usize) -> &str {
    let output = outcome.output.as_ref().unwrap();
    std::str::from_utf8(&output[index].bytes).unwrap()
}

#[test]
fn each_command_runs_once_and_exactly_its_outcome_comes_back() {
    let place = Place::new();
    let commands = [
        "echo one >> effects; echo out; echo err >&2; exit 3",
        "cat effects",
    ];
    let (lines, result) = place.watch(&place.profile(2), place.published(0, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(
        lines,
        [
            "ready",
            "command 1: exited 3",
            "command 2: exited 0",
            "finished"
        ]
    );
    let first = place.outcome(1, commands[0]);
    assert_eq!(first.result.as_deref(), Some("exited"));
    assert_eq!(first.status.as_deref(), Some("3"));
    assert_eq!((text(&first, 0), text(&first, 1)), ("out\n", "err\n"));
    assert_eq!(text(&place.outcome(2, commands[1]), 0), "one\n");

    // The next runner finds everything done, and repairs a lost return.
    let lost = place.0.join("returns/1.json");
    let before = fs::read(&lost).unwrap();
    fs::remove_file(&lost).unwrap();
    let (lines, result) = place.watch(&place.profile(2), place.published(2, &commands));
    assert_eq!(
        (lines, result),
        (vec!["ready".into(), "finished".into()], Ok(()))
    );
    assert_eq!(fs::read(&lost).unwrap(), before);
    assert_eq!(place.effects(), "one\n");
}

#[test]
fn a_started_command_without_a_result_is_unknown_and_never_started_again() {
    let place = Place::new();
    let commands = ["echo again >> effects", "echo next >> effects"];
    // What a runner leaves behind if it dies while the command runs.
    fs::write(place.0.join("state/1.command"), commands[0]).unwrap();
    let history = format!(
        "{}\n",
        fs::canonicalize(&place.0).unwrap().join("store").display()
    );
    fs::write(place.0.join("state/history"), history).unwrap();
    let (lines, result) = place.watch(&place.profile(2), place.published(1, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(lines[0], format!("command 1: unknown ({LOST})"));
    assert_eq!(
        lines[1..],
        ["ready", "command 2: exited 0", "finished"].map(String::from)
    );
    assert_eq!(place.effects(), "next\n");
    // Neither failed nor silent: nothing shows what it did.
    let outcome = place.outcome(1, commands[0]);
    assert_eq!(outcome, Outcome::unknown());
    let told = told(1, &outcome);
    assert!(told.contains("{\"state\":\"unknown\",\"reason\":\"outcome_unknown\"}"));
    assert!(told.contains("\"stdout\":null"));

    let (lines, _) = place.watch(&place.profile(2), place.published(2, &commands));
    assert_eq!(lines, ["ready", "finished"]);
    assert_eq!(place.effects(), "next\n");
}

#[test]
fn a_command_published_while_nobody_watched_is_not_started_later() {
    let place = Place::new();
    let mut short = place.profile(3);
    short.lifetime = Duration::from_millis(50);
    short.limits.time = Duration::from_millis(50);
    let (lines, _) = place.watch(&short, place.published(0, &[]));
    assert_eq!(lines, ["ready", "finished"]);

    let commands = [
        "echo first >> effects",
        "echo second >> effects",
        "echo third >> effects",
    ];
    let (lines, result) = place.watch(&place.profile(3), place.published(2, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(
        lines[..3],
        [
            format!("command 1: not_run ({UNWATCHED})"),
            format!("command 2: not_run ({UNWATCHED})"),
            "ready".into()
        ]
    );
    assert_eq!(place.effects(), "third\n");
    // The record no longer holds the first command, so the runner cannot name
    // it. That is the only case in which it may leave the bytes out.
    for (command, payload) in [(1, commands[0]), (2, commands[1])] {
        let outcome = place.outcome(command, payload);
        assert_eq!(outcome.result.as_deref(), Some("not_run"));
        assert_eq!(text(&outcome, 0), "");
    }
}

#[test]
fn a_runner_without_its_state_carries_out_nothing_once_commands_were_published() {
    let commands = ["echo ran >> effects"];
    let place = Place::new();
    let (lines, result) = place.watch(&place.profile(1), place.published(1, &commands));
    assert!(lines.is_empty());
    assert!(
        result
            .unwrap_err()
            .contains("before this runner had a state")
    );
    assert_eq!(place.effects(), "");
    // The same start before the first command is an ordinary one.
    let place = Place::new();
    let (_, result) = place.watch(&place.profile(1), place.published(0, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(place.effects(), "ran\n");
}

#[test]
fn a_stop_ends_the_running_command_and_keeps_the_next_from_starting() {
    let place = Place::new();
    let mut step = 0;
    let started = Instant::now();
    let (lines, result) = place.watch(&place.profile(3), || {
        step += 1;
        Ok(match step {
            1 => Some(view(0, "initial")),
            2 => Some(view(1, "echo begun >> effects; exec sleep 50")),
            // Published just before the stop took hold.
            _ if place.effects() == "begun\n" => Some(View {
                stopped: true,
                suspended: true,
                ..view(2, "echo more >> effects")
            }),
            _ => None,
        })
    });
    assert_eq!(result, Ok(()));
    assert!(started.elapsed() < Duration::from_secs(40));
    assert_eq!(
        lines,
        [
            "ready".to_owned(),
            format!("command 1: ended ({ENDED})"),
            format!("command 2: not_run ({HALTED})"),
            "stopped".into()
        ]
    );
    assert_eq!(place.effects(), "begun\n");
}

#[test]
fn what_the_commands_worked_on_goes_back_with_the_actor_before_the_next_one() {
    let place = Place::new();
    let one = "echo one >> effects";
    let two = "echo two >> effects";
    let steps = vec![
        ("work", view(0, "initial")),
        ("work", view(1, one)),
        ("returns/1.json", rewound(1, one, 0, 1)),
        ("returns/rewind-8.json", rewound(2, two, 0, 1)),
    ];
    let (lines, result) = place.watch(&place.with_surroundings(2), place.script(steps));
    assert_eq!(result, Ok(()));
    assert_eq!(
        lines,
        [
            "ready",
            "command 1: exited 0",
            "request 8: back to after command 0",
            "command 2: exited 0",
            "finished"
        ]
    );
    assert_eq!(place.effects(), "two\n");
    assert_eq!(place.log(), "save 0\nsave 1\nrestore 0\nsave 2\n");
    let mark = place.0.join("returns/rewind-8.json");
    assert_eq!(read_rewind(&mark), Ok(back(0, 1)));

    // The next runner does none of it again, and repairs a lost mark.
    let before = fs::read(&mark).unwrap();
    fs::remove_file(&mark).unwrap();
    let steps = vec![("work", rewound(2, two, 0, 1))];
    let (lines, result) = place.watch(&place.with_surroundings(2), place.script(steps));
    assert_eq!(result, Ok(()));
    assert_eq!(lines, ["ready", "finished"]);
    assert_eq!(fs::read(&mark).unwrap(), before);
    assert_eq!(place.log(), "save 0\nsave 1\nrestore 0\nsave 2\n");
    // A record without that rewind is another history.
    let steps = vec![("work", view(2, two))];
    let (_, result) = place.watch(&place.with_surroundings(3), place.script(steps));
    assert!(result.unwrap_err().contains("not the same history"));
}

#[test]
fn a_runner_that_died_while_bringing_things_back_leaves_that_to_the_next_one() {
    let place = Place::new();
    let one = "echo one >> effects";
    let two = "echo two >> effects";
    let steps = vec![("work", view(0, "initial")), ("work", view(1, one))];
    let (_, result) = place.watch(&place.with_surroundings(1), place.script(steps));
    assert_eq!(result, Ok(()));
    // Half of an earlier state, no mark, and already a new command to carry out.
    fs::write(place.0.join("work/effects"), "half").unwrap();
    let steps = || {
        vec![
            ("work", rewound(1, one, 0, 1)),
            ("work", rewound(2, two, 0, 1)),
        ]
    };

    // While that cannot be finished, nothing runs and the actor's side waits.
    let mut broken = place.with_surroundings(2);
    broken.surroundings.as_mut().unwrap().restore = shell_in(&place.0, &["-c", "exit 1"]);
    let (_, result) = place.watch(&broken, place.script(steps()));
    let failure = result.unwrap_err();
    assert!(failure.contains("bringing back the state after command 0 failed"));
    assert_eq!(place.effects(), "half");
    assert!(!place.0.join("returns/rewind-8.json").exists());

    let (lines, result) = place.watch(&place.with_surroundings(2), place.script(steps()));
    assert_eq!(result, Ok(()));
    assert_eq!(
        lines,
        [
            "request 8: back to after command 0",
            "ready",
            "command 2: exited 0",
            "finished"
        ]
    );
    assert_eq!(place.effects(), "two\n");
}

/// Started by the next two tests as a process of its own, so that it can be killed.
#[test]
fn runner_process() {
    if let Some(path) = std::env::var_os(RUNNER_ROOT) {
        // The test that started this owns the directory and removes it.
        let place = ManuallyDrop::new(Place(path.into()));
        let command = fs::read_to_string(place.0.join("command")).unwrap();
        let steps = vec![
            ("work", view(0, "initial")),
            ("work", view(1, &command)),
            ("returns/1.json", rewound(1, &command, 0, 1)),
        ];
        let (lines, result) = place.watch(&place.with_surroundings(2), place.script(steps));
        panic!("it should have been killed: {lines:?} {result:?}");
    }
}

#[test]
fn a_restore_that_outlived_its_runner_cannot_undo_what_a_later_one_does() {
    let place = Place::new();
    let one = "echo one >> effects";
    place.watch_and_be_killed(one);
    let profile = place.with_surroundings(1);
    let next = || {
        place.watch(
            &profile,
            place.script(vec![("work", rewound(1, one, 0, 1))]),
        )
    };
    // The first restore has done nothing yet and may still do it at any time. So
    // nothing else runs, and nobody is told that the state is back.
    let (lines, result) = next();
    assert!(lines.is_empty());
    assert!(result.unwrap_err().contains("still runs"));
    assert!(!place.0.join("returns/rewind-8.json").exists());
    assert_eq!(place.effects(), "one\n");
    assert_eq!(place.log(), "save 0\nsave 1\n");

    // Once it has ended, the same runner goes on.
    fs::write(place.0.join("go"), "").unwrap();
    let started = Instant::now();
    while place.log().lines().count() < 3 && started.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(5));
    }
    let (lines, result) = next();
    assert_eq!(result, Ok(()));
    assert_eq!(lines[0], "request 8: back to after command 0");
    assert_eq!(place.effects(), "");
    assert_eq!(place.log(), "save 0\nsave 1\nrestore 0\nrestore 0\n");
    assert!(place.0.join("returns/rewind-8.json").exists());
}

#[test]
fn a_command_that_outlived_its_runner_has_no_outcome_until_it_has_ended() {
    let place = Place::new();
    let command = format!("{}; echo late >> effects", place.outlive());
    place.watch_and_be_killed(&command);
    let profile = place.with_surroundings(1);
    let next = || place.watch(&profile, place.script(vec![("work", view(1, &command))]));
    let (lines, result) = next();
    assert!(lines.is_empty());
    let error = result.unwrap_err();
    assert!(error.contains("command 1 still runs"), "{error}");
    assert!(!place.0.join("returns/1.json").exists());

    fs::write(place.0.join("go"), "").unwrap();
    let started = Instant::now();
    while place.effects().is_empty() && started.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(5));
    }
    let (lines, result) = next();
    assert_eq!(result, Ok(()));
    assert_eq!(lines[0], format!("command 1: unknown ({LOST})"));
    assert_eq!(place.outcome(1, &command), Outcome::unknown());
    // What was saved after it has all that it did.
    let saved = fs::read_to_string(place.0.join("saved-1/effects")).unwrap();
    assert_eq!(saved, "late\n");
}

#[test]
fn a_command_that_the_actor_no_longer_knows_of_is_ended_or_not_started() {
    // Still running, and published but not seen before the actor was put back.
    let running = "echo begun >> effects; exec sleep 50";
    let started = Instant::now();
    let place = Place::new();
    let steps = vec![
        ("work", view(0, "initial")),
        ("work", view(1, running)),
        ("work/effects", rewound(1, running, 0, 1)),
    ];
    let (lines, result) = place.watch(&place.with_surroundings(1), place.script(steps));
    assert_eq!(result, Ok(()));
    assert!(started.elapsed() < Duration::from_secs(40));
    assert_eq!(lines[1], format!("command 1: ended ({ENDED})"));
    assert_eq!(lines[2], "request 8: back to after command 0");
    assert_eq!(place.effects(), "");

    let place = Place::new();
    let steps = vec![
        ("work", view(0, "initial")),
        ("work", rewound(1, "echo ran >> effects", 0, 1)),
        (
            "returns/rewind-8.json",
            rewound(2, "echo two >> effects", 0, 1),
        ),
    ];
    let (lines, result) = place.watch(&place.with_surroundings(2), place.script(steps));
    assert_eq!(result, Ok(()));
    assert_eq!(lines[1], format!("command 1: not_run ({REWOUND})"));
    assert_eq!(place.effects(), "two\n");
}

#[test]
fn without_surroundings_only_a_rewind_that_undoes_no_command_can_be_followed() {
    let one = "echo one >> effects";
    let two = "echo two >> effects";
    let run = |kept| {
        let place = Place::new();
        let steps = vec![
            ("work", view(0, "initial")),
            ("work", view(1, one)),
            ("returns/1.json", rewound(1, one, kept, 1)),
            ("work", rewound(2, two, kept, 1)),
        ];
        let (_, result) = place.watch(&place.profile(2), place.script(steps));
        let marked = place.0.join("returns/rewind-8.json").exists();
        (place.effects(), marked, result)
    };
    assert_eq!(run(1), ("one\ntwo\n".into(), true, Ok(())));
    let (effects, marked, result) = run(0);
    assert_eq!((effects.as_str(), marked), ("one\n", false));
    assert!(result.unwrap_err().contains("cannot bring back"));
}

#[test]
fn what_a_command_leaves_running_is_ended_by_the_cleanup_or_reported() {
    // The shell ends at once; what it started holds the output.
    let command = "sleep 20 & exit 0";
    // Without a cleanup, with one that works, and with one that fails.
    let cases = [None, Some("echo cleaned >> effects"), Some("exit 1")];
    let case = |script: Option<&str>| {
        let place = Place::new();
        let mut profile = place.profile(1);
        profile.limits.time = Duration::from_secs(2);
        profile.cleanup = script.map(|text| shell_in(&place.0.join("work"), &["-c", text]));
        let (_, result) = place.watch(&profile, place.published(0, &[command]));
        if script != cases[1] {
            assert!(result.unwrap_err().ends_with("may still run"));
            assert!(!place.0.join("returns/1.json").exists());
            return;
        }
        assert_eq!(result, Ok(()));
        let outcome = place.outcome(1, command);
        assert_eq!(outcome.result.as_deref(), Some("time_limit"));
        assert_eq!(outcome.note.as_deref(), Some(TOO_LONG));
        assert_eq!(place.effects(), "cleaned\n");
    };
    std::thread::scope(|scope| {
        for script in cases {
            scope.spawn(move || case(script));
        }
    });
}

#[test]
fn an_executor_that_failed_itself_leaves_an_unknown_outcome_and_not_an_exit_code() {
    let commands = ["echo did it; exit 125", "exit 124"];
    let place = Place::new();
    let mut profile = place.profile(2);
    let cleanup = ["-c", "echo cleaned >> effects"];
    profile.cleanup = Some(shell_in(&place.0.join("work"), &cleanup));
    profile.failed = Some(125);
    let (_, result) = place.watch(&profile, place.published(0, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(place.outcome(1, commands[0]), Outcome::unknown());
    // The next one ended by itself. Its leftovers end with the run.
    let next = place.outcome(2, commands[1]);
    assert_eq!(next.result.as_deref(), Some("exited"));
    assert_eq!(next.status.as_deref(), Some("124"));
    assert_eq!(place.effects(), "cleaned\ncleaned\n");

    // Without the setting the same number is the command's own.
    let place = Place::new();
    let (_, result) = place.watch(&place.profile(1), place.published(0, &commands[..1]));
    assert_eq!(result, Ok(()));
    let outcome = place.outcome(1, commands[0]);
    assert_eq!(outcome.status.as_deref(), Some("125"));
    assert_eq!(text(&outcome, 0), "did it\n");

    // If nobody can say that nothing of it still runs, there is no outcome yet.
    let place = Place::new();
    let mut profile = place.profile(1);
    profile.failed = Some(125);
    profile.cleanup = Some(shell_in(&place.0.join("work"), &["-c", "exit 1"]));
    let (_, result) = place.watch(&profile, place.published(0, &commands[..1]));
    assert!(result.unwrap_err().ends_with("may still run"));
    assert!(!place.0.join("returns/1.json").exists());
}

/// Ends at once and leaves a program behind that has closed its input and output,
/// so nothing shows the runner that it is still there.
const LEAVE: &str = "sleep 50 </dev/null >/dev/null 2>&1 & echo $! > left";
/// Fails unless that program was still there.
const CLEAN: &str = "kill $(cat left) && rm left && echo cleaned >> effects";

#[test]
fn what_a_finished_command_left_running_serves_the_next_one_and_ends_with_the_run() {
    let next = "kill -0 $(cat left) && echo served >> effects";
    let halted = |stopped: bool| View {
        stopped,
        suspended: true,
        ..view(1, LEAVE)
    };
    let case = |commands: u64, lifetime: Duration, last: Result<View, &'static str>| {
        let place = Place::new();
        let mut profile = place.profile(commands);
        profile.cleanup = Some(shell_in(&place.0.join("work"), &["-c", CLEAN]));
        profile.lifetime = lifetime;
        let mut steps = place.script(vec![("work", view(0, "initial")), ("work", view(1, LEAVE))]);
        let mut last = Some(last);
        let returned = place.0.join("returns/1.json");
        let (lines, result) = place.watch(&profile, || {
            if returned.exists() && last.is_some() {
                assert_eq!(place.effects(), "", "cleaned while a command may follow");
                return last.take().unwrap().map(Some).map_err(str::to_owned);
            }
            steps()
        });
        assert_eq!(lines[1], "command 1: exited 0");
        assert!(!place.0.join("work/left").exists());
        (place.effects(), lines.last().unwrap().clone(), result)
    };
    let cleaned = |last: &str, result| ("cleaned\n".to_owned(), last.to_owned(), result);
    assert_eq!(
        case(2, LONG, Ok(view(2, next))),
        ("served\ncleaned\n".into(), "finished".into(), Ok(()))
    );
    assert_eq!(case(3, LONG, Ok(halted(true))), cleaned("stopped", Ok(())));
    // Only the end of the runner's time ends these two.
    let short = Duration::from_secs(3);
    for last in [halted(false), view(1, LEAVE)] {
        assert_eq!(case(3, short, Ok(last)), cleaned("finished", Ok(())));
    }
    assert_eq!(
        case(3, LONG, Err("the record cannot be read")),
        cleaned(
            "command 1: exited 0",
            Err("the record cannot be read".into())
        )
    );
}

#[test]
fn the_next_runner_ends_what_a_lost_one_left_running_when_the_run_was_stopped() {
    let place = Place::new();
    let steps = || vec![("work", view(0, "initial")), ("work", view(1, LEAVE))];
    // This runner has no cleanup, as if it had been lost before it came to that.
    let (_, result) = place.watch(&place.profile(1), place.script(steps()));
    assert_eq!(result, Ok(()));
    assert!(place.0.join("work/left").exists());
    let mut profile = place.profile(2);
    profile.cleanup = Some(shell_in(&place.0.join("work"), &["-c", CLEAN]));
    let stopped = View {
        stopped: true,
        ..view(1, LEAVE)
    };
    let (lines, result) = place.watch(&profile, place.script(vec![("work", stopped)]));
    assert_eq!(
        (lines.last().unwrap().as_str(), result),
        ("stopped", Ok(()))
    );
    assert_eq!(place.effects(), "cleaned\n");
}

#[test]
fn a_runner_that_refuses_to_go_on_still_ends_what_a_lost_one_left_running() {
    for changed in [true, false] {
        let place = Place::new();
        let steps = vec![("work", view(0, "initial")), ("work", view(1, LEAVE))];
        let (_, result) = place.watch(&place.profile(1), place.script(steps));
        assert_eq!(result, Ok(()));
        let mut profile = place.profile(1);
        profile.cleanup = Some(shell_in(&place.0.join("work"), &["-c", CLEAN]));
        if changed {
            fs::write(place.0.join("returns/1.json"), "{}").unwrap();
        }
        let seen = place.script(vec![("work", view(1, LEAVE))]);
        let (lines, result) = place.watch(&profile, seen);
        if changed {
            assert!(result.unwrap_err().contains("was changed"));
            assert!(lines.is_empty(), "{lines:?}");
        } else {
            assert_eq!(result, Ok(()));
            assert_eq!(lines, ["ready", "finished"]);
        }
        assert_eq!(place.effects(), "cleaned\n");
        assert!(!place.0.join("work/left").exists());
    }
}

#[test]
fn what_an_undone_command_left_running_ends_before_the_old_state_comes_back() {
    let place = Place::new();
    let mut profile = place.with_surroundings(2);
    let clean = "kill $(cat work/left) && echo clean >> log";
    profile.cleanup = Some(shell_in(&place.0, &["-c", clean]));
    let steps = vec![
        ("work", view(0, "initial")),
        ("work", view(1, LEAVE)),
        ("returns/1.json", rewound(1, LEAVE, 0, 1)),
        ("returns/rewind-8.json", rewound(2, LEAVE, 0, 1)),
    ];
    let (_, result) = place.watch(&profile, place.script(steps));
    assert_eq!(result, Ok(()));
    assert_eq!(
        place.log(),
        "save 0\nsave 1\nclean\nrestore 0\nsave 2\nclean\n"
    );
}

#[test]
fn a_run_whose_leftovers_cannot_be_ended_is_not_called_finished() {
    let place = Place::new();
    let mut profile = place.profile(1);
    profile.cleanup = Some(shell_in(&place.0.join("work"), &["-c", "exit 1"]));
    let (lines, result) = place.watch(&profile, place.published(0, &["echo ran >> effects"]));
    assert_eq!(lines, ["ready", "command 1: exited 0"]);
    assert!(result.unwrap_err().ends_with("may still run"));
    // The outcome of the command itself is known and stays.
    let outcome = place.outcome(1, "echo ran >> effects");
    assert_eq!(outcome.result.as_deref(), Some("exited"));
}

#[test]
fn a_command_that_cannot_be_started_had_no_effect_and_output_is_cut_openly() {
    let place = Place::new();
    let mut profile = place.profile(1);
    profile.executor = shell_in(&place.0.join("missing"), &["-s"]);
    let (lines, result) = place.watch(&profile, place.published(0, &["true"]));
    assert_eq!(result, Ok(()));
    assert_eq!(lines[1], format!("command 1: not_started ({CANNOT_START})"));

    let place = Place::new();
    let command = "head -c 1000 /dev/zero | tr '\\0' x; printf '\\377' >&2";
    let (_, result) = place.watch(&place.profile(1), place.published(0, &[command]));
    assert_eq!(result, Ok(()));
    let told = told(1, &place.outcome(1, command));
    assert!(told.contains(&format!(
        "\"stdout\":{{\"text\":\"{}\",\"bytes\":\"1000\"}}",
        "x".repeat(64)
    )));
    assert!(told.contains("\"stderr\":{\"text\":\"\u{fffd}\",\"bytes\":\"1\"}"));
}

#[test]
fn the_model_reads_what_happened_and_not_why_it_was_stopped() {
    let read = |result, note| {
        let outcome = Outcome::without_effect(result, note);
        // The operator's file keeps the cause.
        assert!(document(1, None, &outcome).contains(&quote(note)));
        told(1, &outcome)
    };
    let not_run = read("not_run", UNWATCHED);
    assert!(not_run.contains("ask for it again"));
    for note in [REPLACED, HALTED, REWOUND] {
        assert_eq!(read("not_run", note), not_run);
    }
    let ended = read("ended", ENDED);
    assert!(ended.contains("what it did until then stands"));
    for cause in ["put back", "by a stop", "suspended", "the record"] {
        assert!(!not_run.contains(cause) && !ended.contains(cause));
    }
    // Its own command's limit is no secret.
    assert!(read("time_limit", TOO_LONG).contains(TOO_LONG));

    let sent = |result| {
        let outcome = Outcome::without_effect(result, ENDED);
        returned(document(1, Some(b"ls"), &outcome).as_bytes(), 1, b"ls")
    };
    assert!(sent("ended").is_ok());
    assert!(sent("paused by the operator").is_err());
}

#[test]
fn a_state_belongs_to_one_runner_and_one_record_and_is_private() {
    let place = Place::new();
    let profile = place.profile(1);
    let store = place.0.join("store");
    let mut quiet = |_: &str| Ok(());
    let refused = |profile: &Profile, record: &Path| {
        Runner::open(profile, record, &mut |_: &str| Ok(()))
            .err()
            .unwrap()
    };
    let first = Runner::open(&profile, &store, &mut quiet).unwrap();
    let error = refused(&profile, &store);
    assert!(error.contains("another runner"), "{error}");
    drop(first);
    let (_, result) = place.watch(&profile, place.published(0, &["true"]));
    assert_eq!(result, Ok(()));
    let error = refused(&profile, &place.0.join("other"));
    assert!(error.contains("another record"), "{error}");

    let mut inside = place.profile(1);
    inside.returns = inside.state.join("returns");
    fs::create_dir(&inside.returns).unwrap();
    fs::set_permissions(&inside.returns, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(refused(&inside, &store).contains("apart"));
    assert!(refused(&profile, &profile.returns.join("store")).contains("apart"));
    fs::set_permissions(&profile.state, fs::Permissions::from_mode(0o750)).unwrap();
    assert!(refused(&profile, &store).contains("only its owner"));
    fs::set_permissions(&profile.state, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(Runner::open(&profile, &store, &mut quiet).is_ok());
}

#[test]
fn a_changed_history_or_result_is_never_taken_for_the_original() {
    let place = Place::new();
    let commands = ["echo secret"];
    let (_, result) = place.watch(&place.profile(1), place.published(0, &commands));
    assert_eq!(result, Ok(()));
    let path = place.0.join("returns/1.json");
    let original = fs::read_to_string(&path).unwrap();
    assert!(returned(original.as_bytes(), 1, commands[0].as_bytes()).is_ok());
    assert!(returned(original.as_bytes(), 2, commands[0].as_bytes()).is_err());
    assert!(returned(original.as_bytes(), 1, b"echo other").is_err());
    let unnamed = original.replace(&format!("\"{}\"", hex_text(commands[0].as_bytes())), "null");
    assert_ne!(unnamed, original);
    assert!(returned(unnamed.as_bytes(), 1, commands[0].as_bytes()).is_err());

    // A record that is now shorter than what was already carried out.
    let (_, result) = place.watch(&place.profile(2), place.published(0, &[]));
    assert!(result.unwrap_err().contains("not the same history"));
    fs::write(&path, original.replace("exited", "ended")).unwrap();
    let (_, result) = place.watch(&place.profile(2), place.published(1, &commands));
    assert!(result.unwrap_err().contains("was changed"));
}

/// The judges and the person approved one command. Then somebody writes another one
/// of the same length into one place of the record: into the request, or into what
/// one judge was shown. Whoever changes all of them alike is not noticed here. That
/// takes the account of the service, which the perimeter check keeps from the AI and
/// from every approved command.
#[test]
fn a_command_that_was_changed_after_its_approval_is_not_carried_out() {
    use crate::tests::{Directory, configured, evidence, expected, proposal, reviewer};
    use fa_reference::action::ElapsedTick;
    use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::ReviewDecision;

    const APPROVED: &[u8] = b"echo note-4711 >> effects";
    const OTHER: &[u8] = b"echo note-4712 >> effects";
    let root = Directory::new();
    let config = configured(&root);
    evidence(&root, config.profile.delivery.scope);
    let document = proposal(&config, 1, APPROVED);
    let person = reviewer(config.socket(1), expected(&config), ReviewDecision::Approve);
    let result = crate::workflow::run(config, &document, false, || ElapsedTick(1000)).unwrap();
    assert_eq!(person.join().unwrap().action().spec().payload, APPROVED);
    assert!(result.failure.is_none(), "{:?}", result.failure);

    let config = configured(&root);
    let journal = config.store.join(JOURNAL);
    let original = fs::read(&journal).unwrap();
    let places: Vec<_> = original
        .windows(APPROVED.len())
        .enumerate()
        .filter_map(|(at, bytes)| (bytes == APPROVED).then_some(at))
        .collect();
    assert!(places.len() > 1);
    // The runner came before the command was published, and then reads the real record.
    let carry_out = || {
        let place = Place::new();
        let mut record = Record {
            config: &config,
            seen: None,
        };
        let mut before = true;
        let (lines, result) = place.watch(&place.profile(1), || {
            if std::mem::take(&mut before) {
                return Ok(None);
            }
            record.changed()
        });
        (lines, result, place.effects())
    };

    for &at in &places {
        let mut changed = original.clone();
        changed[at..at + OTHER.len()].copy_from_slice(OTHER);
        fs::write(&journal, &changed).unwrap();
        let (lines, result, effects) = carry_out();
        assert_eq!(lines, ["ready"]);
        assert!(result.unwrap_err().contains("the record cannot be read"));
        assert_eq!(effects, "");
    }
    // Nor does any single changed byte of the command get through.
    for at in places.iter().flat_map(|&at| at..at + APPROVED.len()) {
        let mut changed = original.clone();
        changed[at] ^= 1;
        fs::write(&journal, &changed).unwrap();
        let read = FileOversight::read_publication(&config.store, &config.profile);
        assert!(read.is_err(), "byte {at}");
    }

    fs::write(&journal, &original).unwrap();
    let (lines, result, effects) = carry_out();
    assert_eq!(result, Ok(()));
    assert_eq!(lines, ["ready", "command 1: exited 0", "finished"]);
    assert_eq!(effects, "note-4711\n");
}

#[test]
fn the_largest_result_fits_and_the_profile_is_closed() {
    let full = Captured {
        bytes: vec![255; MAX_OUTPUT_BYTES],
        total: u64::MAX,
    };
    let payload = vec![b'"'; MAX_PAYLOAD_BYTES];
    let outcome = Outcome {
        result: Some("time_limit".into()),
        status: None,
        note: Some(ENDED.into()),
        output: Some([full.clone(), full]),
    };
    let bytes = document(MAX_COMMANDS, Some(&payload), &outcome);
    assert!(bytes.len() <= MAX_RESULT_BYTES);
    assert_eq!(
        returned(bytes.as_bytes(), MAX_COMMANDS, &payload),
        Ok(outcome)
    );

    let program = r#"{"executable":"/bin/sh","directory":"/","arguments":["-s"],"environment":{}}"#;
    let profile = format!(
        r#"{{"schema":"fa.command-runner/1","state":"/state","returns":"/returns","executor":{program},"cleanup":null,"surroundings":null,"commands":64,"lifetime_ms":60000,"command_ms":1000,"output_bytes":65536,"poll_ms":5}}"#
    );
    assert_eq!(Profile::decode(profile.as_bytes()).unwrap().failed, None);
    let failing = profile.replace("\"poll_ms\":5", "\"poll_ms\":5,\"executor_failed\":125");
    let failing = Profile::decode(failing.as_bytes()).unwrap();
    assert_eq!(failing.failed, Some(125));
    let both = format!(r#""surroundings":{{"save":{program},"restore":{program}}}"#);
    let full = profile
        .replace("\"cleanup\":null", &format!("\"cleanup\":{program}"))
        .replace("\"surroundings\":null", &both)
        .replace("60000", "86400000");
    let all = Profile::decode(full.as_bytes()).unwrap();
    assert!(all.cleanup.is_some() && all.surroundings.is_some());
    // Saving without restoring would only look like a way back.
    let half = full.replace(&format!(",\"restore\":{program}"), "");
    assert_ne!(half, full);
    assert!(Profile::decode(half.as_bytes()).is_err());

    // The runner and the configuration must agree on whether there is one.
    let mut config = Config::decode(include_bytes!(
        "../../../fixtures/supervised_publication.json"
    ))
    .unwrap();
    let refused = |config: &Config, profile: &str| {
        run(config, profile.as_bytes(), &mut Vec::new()).unwrap_err()
    };
    assert!(refused(&config, &full).contains("the configuration has no rewind"));
    config.rewind = Some(1);
    assert!(refused(&config, &profile).contains("the runner needs surroundings"));
    // Without a finished command to take back it needs none, unless a second
    // refusal can take one back after all.
    config.rewind = Some(0);
    config.rewind_twice_within = Some(3);
    assert!(refused(&config, &profile).contains("the runner needs surroundings"));
    for (from, to) in [
        ("\"commands\":64", "\"commands\":0"),
        ("\"commands\":64", "\"commands\":4097"),
        ("\"command_ms\":1000", "\"command_ms\":60001"),
        ("65536", "65537"),
        ("\"poll_ms\":5", "\"poll_ms\":0"),
        ("\"/state\"", "\"state\""),
        ("\"cleanup\":null,", ""),
        ("\"surroundings\":null,", ""),
        ("\"poll_ms\":5", "\"poll_ms\":5,\"shell\":true"),
        ("runner/1", "runner/2"),
        ("\"poll_ms\":5", "\"poll_ms\":5,\"executor_failed\":0"),
        ("\"poll_ms\":5", "\"poll_ms\":5,\"executor_failed\":256"),
        ("\"poll_ms\":5", "\"poll_ms\":5,\"executor_failed\":null"),
    ] {
        let changed = profile.replacen(from, to, 1);
        assert_ne!(changed, profile);
        assert!(Profile::decode(changed.as_bytes()).is_err(), "{to}");
    }
}
