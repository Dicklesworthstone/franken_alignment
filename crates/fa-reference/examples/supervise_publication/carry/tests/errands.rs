//! Errands against a small server that stands for the world outside. It has a door of its
//! own: who comes without the key is turned away. It notes who came and what was left
//! there, so it says what really happened outside, and not what the runner believes.
use super::*;
use crate::carry::errands::{ARRIVED, Asked, MAX_KEY_BYTES, REFUSED, WITHHELD, shows};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex};

const ADDRESS: &str = "FA_TEST_OUTSIDE_ADDRESS";
const KEY_NAME: &str = "FA_TEST_OUTSIDE_KEY";
const KEY: &str = "k3y-Of_the/outside+world";
const OTHER_KEY: &str = "another-key-of-the-same-door";
const REPORT: &str = "errand report\nall is well";

/// What the server saw, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Visit {
    TurnedAway,
    Left(String),
}

fn left(text: &str) -> Visit {
    Visit::Left(text.into())
}

/// A server with one key. It answers with what `says` makes of the key and the text.
struct Outside {
    address: PathBuf,
    key: Arc<Mutex<String>>,
    visits: Arc<Mutex<Vec<Visit>>>,
}

impl Outside {
    fn open(place: &Place, says: fn(&str, &str) -> String) -> Self {
        let outside = Self {
            address: place.0.join("door"),
            key: Arc::new(Mutex::new(KEY.into())),
            visits: Arc::default(),
        };
        let door = UnixListener::bind(&outside.address).unwrap();
        let (key, visits) = (Arc::clone(&outside.key), Arc::clone(&outside.visits));
        // It ends with the process of the test.
        std::thread::spawn(move || {
            for visitor in door.incoming() {
                let mut visitor = visitor.unwrap();
                let (mut shown, mut text) = (String::new(), String::new());
                let mut from = BufReader::new(visitor.try_clone().unwrap());
                from.read_line(&mut shown).unwrap();
                from.read_to_string(&mut text).unwrap();
                let right = key.lock().unwrap().clone();
                let (visit, answer) = if shown.trim_end() == right {
                    let answer = says(&right, &text);
                    (Visit::Left(text), answer)
                } else {
                    (Visit::TurnedAway, "no".into())
                };
                visits.lock().unwrap().push(visit);
                visitor.write_all(answer.as_bytes()).unwrap();
            }
        });
        outside
    }

    fn visits(&self) -> Vec<Visit> {
        self.visits.lock().unwrap().clone()
    }

    /// The profile's part for one errand, as the operator writes it.
    fn errand(&self, key_file: &Path) -> String {
        format!(
            r#"{{"report":{{"program":{{"executable":{},"directory":"/","arguments":["--exact","carry::tests::errands::visitor","--nocapture"],"environment":{{"{ADDRESS}":{}}}}},"key_file":{},"key_name":"{KEY_NAME}","text_bytes":12}}}}"#,
            quote(std::env::current_exe().unwrap().to_str().unwrap()),
            quote(self.address.to_str().unwrap()),
            quote(key_file.to_str().unwrap()),
        )
    }
}

/// The program of the errand: it shows the key at the door, hands over the text that it was
/// given, and prints the answer. In an ordinary run of the tests it has no address.
#[test]
fn visitor() {
    let Some(address) = std::env::var_os(ADDRESS) else {
        return;
    };
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let mut door = UnixStream::connect(address).unwrap();
    door.write_all(format!("{}\n{text}", std::env::var(KEY_NAME).unwrap()).as_bytes())
        .unwrap();
    door.shutdown(std::net::Shutdown::Write).unwrap();
    let mut answer = String::new();
    door.read_to_string(&mut answer).unwrap();
    println!("<{answer}>");
    assert_ne!(answer, "no");
}

fn read(text: &str) -> Result<Errands, String> {
    let limits = strict_json::Limits {
        max_bytes: 65_536,
        max_depth: 4,
        max_items: 512,
        max_string_bytes: 8192,
    };
    Errands::read(strict_json::parse(text.as_bytes(), limits).unwrap())
}

fn key_file(place: &Place, key: &str, mode: u32) -> PathBuf {
    let path = place.0.join("key");
    fs::write(&path, format!("{key}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    path
}

fn with_errand(place: &Place, outside: &Outside, commands: u64) -> Profile {
    let key = key_file(place, KEY, 0o600);
    let mut profile = place.profile(commands);
    profile.errands = read(&outside.errand(&key)).unwrap();
    profile.limits.output = 4096;
    profile
}

/// Everything the runner kept and returned. The key's own file is not among it.
fn everything_kept(place: &Place) -> Vec<u8> {
    ["state", "returns", "work"]
        .iter()
        .flat_map(|name| fs::read_dir(place.0.join(name)).unwrap())
        .flat_map(|entry| fs::read(entry.unwrap().path()).unwrap())
        .collect()
}

#[test]
fn an_errand_is_done_once_outside_and_its_key_stays_with_the_gate() {
    let place = Place::new();
    let outside = Outside::open(&place, |_, text| format!("stored {} bytes", text.len()));
    let profile = with_errand(&place, &outside, 3);
    // A command gets no key, whatever it says.
    let attempt = format!("echo errand report; env | grep {KEY_NAME}");
    let commands = ["echo looked", REPORT, &attempt];
    let (lines, result) = place.watch(&profile, place.published(0, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(
        lines,
        [
            "ready",
            "command 1: exited 0",
            "command 2: exited 0",
            "command 3: exited 1",
            "finished"
        ]
    );
    assert_eq!(text(&place.outcome(1, commands[0]), 0), "looked\n");
    let answer = place.outcome(2, REPORT);
    assert!(text(&answer, 0).contains("<stored 11 bytes>"), "{answer:?}");
    assert_eq!(text(&place.outcome(3, &attempt), 0), "errand report\n");
    assert_eq!(outside.visits(), [left("all is well")]);
    assert!(!shows(KEY.as_bytes(), &everything_kept(&place)));

    // Another runner finds the result and goes nowhere.
    let record = place.script(vec![("work", view(3, &attempt))]);
    let (lines, result) = place.watch(&profile, record);
    assert_eq!(result, Ok(()));
    assert_eq!(lines, ["ready", "finished"]);
    assert_eq!(outside.visits(), [left("all is well")]);
}

#[test]
fn what_is_not_an_errand_of_the_operator_goes_nowhere() {
    let refused = [
        "errand",
        "errand ",
        " errand report\nall is well",
        "\nerrand report\nall is well",
        "errand\treport\nall is well",
        "errand: report\nall is well",
        "errand repor\nall is well",
        "errand reports\nall is well",
        "errand report \nall is well",
        "errand  report\nall is well",
        "errand Report\nall is well",
        "errand report\r\nall is well",
        "errand ../report\nall is well",
        // One byte more than the operator allows.
        "errand report\nall is well!!",
    ];
    for payload in refused {
        let place = Place::new();
        let outside = Outside::open(&place, |_, _| String::new());
        let profile = with_errand(&place, &outside, 1);
        let (lines, result) = place.watch(&profile, place.published(0, &[payload]));
        assert_eq!(result, Ok(()));
        assert_eq!(lines[1], format!("command 1: refused ({REFUSED})"));
        assert!(told(1, &place.outcome(1, payload)).contains(REFUSED));
        assert!(outside.visits().is_empty(), "{payload:?}");
        assert!(!place.0.join("state/1.command").exists());
    }
    // Without any errand the letter below is no command either.
    let place = Place::new();
    let letter = "errand report\necho done >> effects";
    let (lines, result) = place.watch(&place.profile(1), place.published(0, &[letter]));
    assert_eq!(result, Ok(()));
    assert_eq!(lines[1], format!("command 1: refused ({REFUSED})"));
    assert_eq!(place.effects(), "");
    // With exactly as much text as is allowed, and with none.
    let place = Place::new();
    let outside = Outside::open(&place, |_, _| String::new());
    let profile = with_errand(&place, &outside, 3);
    let commands = ["errand report\nall is well!", "errand report", "errands"];
    let (lines, result) = place.watch(&profile, place.published(0, &commands));
    assert_eq!(result, Ok(()));
    assert_eq!(outside.visits(), [left("all is well!"), left("")]);
    // Another word is a command like any other, and the shell does not know it.
    assert_eq!(lines[3], "command 3: exited 127");
}

#[test]
fn a_server_that_repeats_the_key_is_not_quoted() {
    fn plain(key: &str, _: &str) -> String {
        format!("welcome, holder of {key}")
    }
    fn hexadecimal(key: &str, _: &str) -> String {
        hex_text(key.as_bytes()).to_uppercase()
    }
    fn nearly(key: &str, _: &str) -> String {
        format!("welcome, holder of {}", &key[..key.len() - 1])
    }
    for (says, hidden) in [
        (plain as fn(&str, &str) -> String, true),
        (hexadecimal, true),
        (nearly, false),
    ] {
        let place = Place::new();
        let outside = Outside::open(&place, says);
        let profile = with_errand(&place, &outside, 1);
        let (_, result) = place.watch(&profile, place.published(0, &[REPORT]));
        assert_eq!(result, Ok(()));
        // It went out either way, and the AI is told so.
        assert_eq!(outside.visits(), [left("all is well")]);
        let outcome = place.outcome(1, REPORT);
        assert_eq!(outcome.status.as_deref(), Some("0"));
        assert_eq!(outcome.output.is_none(), hidden);
        assert_eq!(told(1, &outcome).contains(WITHHELD), hidden);
        assert!(!shows(KEY.as_bytes(), &everything_kept(&place)));
    }
}

#[test]
fn a_key_is_found_in_every_form_that_is_promised_and_cut_output_does_not_hide_it() {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    // Written out plainly, bit by bit, so that it shares nothing with the search.
    let base64 = |bytes: &[u8]| -> Vec<u8> {
        let bits: Vec<u8> = bytes
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |bit| (byte >> bit) & 1))
            .collect();
        bits.chunks(6)
            .map(|six| (0..6).fold(0, |all, at| 2 * all + six.get(at).copied().unwrap_or(0)))
            .map(|value| LETTERS[usize::from(value)])
            .collect()
    };
    for length in 8..40_u8 {
        // No byte comes twice.
        let key: Vec<u8> = (0..length)
            .map(|at| b'!' + u8::try_from(u32::from(at) * 37 % 90).unwrap())
            .collect();
        for before in 0..7 {
            for after in 0..4 {
                let around = [&vec![b'~'; before][..], &key, &vec![b'~'; after]].concat();
                assert!(shows(&key, &around));
                assert!(shows(&key, hex_text(&around).as_bytes()));
                let encoded = base64(&around);
                assert!(shows(&key, &encoded), "{length} {before} {after}");
                let wrapped = encoded.chunks(5).collect::<Vec<_>>().join(&b"\r\n"[..]);
                assert!(shows(&key, &wrapped));
            }
        }
        // Everything but its last byte is not the key.
        let short = &key[..key.len() - 1];
        assert!(!shows(&key, short));
        assert!(!shows(&key, hex_text(short).as_bytes()));
        assert!(!shows(&key, &base64(&short[..short.len() - 1])));
        assert!(!shows(&key, b""));
    }
    // A key of several lines is known by each long line, but not by a short one, nor by the
    // line that every such key begins with.
    let long =
        b"-----BEGIN EXAMPLE KEY-----\r\nb3BlbnNzaC1rZXktdjEAAAAA\r\nAAAA==\r\n-----END KEY-----";
    assert!(shows(long, b"x b3BlbnNzaC1rZXktdjEAAAAA y"));
    assert!(shows(long, &base64(b"b3BlbnNzaC1rZXktdjEAAAAA")));
    assert!(!shows(long, b"x AAAA== y"));
    assert!(!shows(long, b"-----BEGIN EXAMPLE KEY-----"));
    // Settings with the key in them: a server repeats the key, and not the line.
    for settings in [
        "header = \"Authorization: Bearer 0123456789abcdef\"",
        r#"{"name":"gate","token":"0123456789abcdef"}"#,
        "machine intake login gate password 0123456789abcdef",
    ] {
        assert!(shows(settings.as_bytes(), b"<0123456789abcdef>"));
        assert!(!shows(settings.as_bytes(), b"<0123456789abcde>"));
    }
}

/// What is kept ends within the key, in the longest form that is promised. So somebody would
/// have the most of it, if the search ended where the keeping ends.
#[test]
fn output_that_is_cut_within_the_key_is_not_shown() {
    let key: String = ('a'..'x').cycle().take(MAX_KEY_BYTES).collect();
    for (script, kept, hidden) in [
        ("printf %s \"$KEY\"", MAX_KEY_BYTES - 1, true),
        // Two digits and a blank for each byte, with a line break after every sixteenth.
        (
            "printf %s \"$KEY\" | od -An -v -tx1",
            2 * MAX_KEY_BYTES,
            true,
        ),
        ("printf %s \"${KEY#?}\"", MAX_KEY_BYTES - 1, false),
    ] {
        let place = Place::new();
        let mut profile = place.profile(1);
        profile.errands = by_script(&key_file(&place, &key, 0o600), script);
        profile.limits.output = kept;
        let (_, result) = place.watch(&profile, place.published(0, &["errand slow"]));
        assert_eq!(result, Ok(()));
        let outcome = place.outcome(1, "errand slow");
        assert_eq!(outcome.status.as_deref(), Some("0"));
        assert_eq!(outcome.output.is_none(), hidden, "{script}");
    }
}

#[test]
fn a_key_counts_as_it_is_at_that_moment_and_only_if_nobody_else_can_read_it() {
    let place = Place::new();
    let outside = Outside::open(&place, |_, _| String::new());
    let mut profile = with_errand(&place, &outside, 0);
    let mut ask = || {
        let before = profile.commands;
        profile.commands += 1;
        let commands = vec![REPORT; usize::try_from(profile.commands).unwrap()];
        let (_, result) = place.watch(&profile, place.published(before, &commands));
        assert_eq!(result, Ok(()));
        let outcome = place.outcome(profile.commands, REPORT);
        (outcome.result.unwrap(), outcome.status)
    };
    let not_started = || ("not_started".to_owned(), None);
    let exited = |code: &str| ("exited".to_owned(), Some(code.to_owned()));
    let key = place.0.join("key");
    // The same file, if it were somebody else's.
    let owner = fs::metadata(&key).unwrap().uid();
    let errand = read(&outside.errand(&key)).unwrap();
    let Asked::Errand(errand, _) = errand.asked(REPORT.as_bytes()) else {
        panic!("it is an errand");
    };
    assert_eq!(errand.key(owner).unwrap(), KEY.as_bytes());
    assert!(errand.key(owner + 1).is_err());

    assert_eq!(ask(), exited("0"));
    for (text, mode) in [(KEY, 0o640), (KEY, 0o604), ("short", 0o600), ("", 0o600)] {
        key_file(&place, text, mode);
        assert_eq!(ask(), not_started(), "{text:?} {mode:o}");
    }
    key_file(&place, KEY, 0o600);
    fs::rename(&key, place.0.join("elsewhere")).unwrap();
    assert_eq!(ask(), not_started());
    std::os::unix::fs::symlink(place.0.join("elsewhere"), &key).unwrap();
    assert_eq!(ask(), not_started());
    assert_eq!(outside.visits(), [left("all is well")]);
    fs::rename(place.0.join("elsewhere"), &key).unwrap();
    assert_eq!(ask(), exited("0"));

    // The door gets a new key. The old one is turned away, and the new one is let in.
    *outside.key.lock().unwrap() = OTHER_KEY.into();
    assert_eq!(ask(), exited("101"));
    key_file(&place, OTHER_KEY, 0o600);
    assert_eq!(ask(), exited("0"));
    let well = || left("all is well");
    assert_eq!(
        outside.visits(),
        [well(), well(), Visit::TurnedAway, well()]
    );
}

#[test]
fn a_stop_and_a_lost_runner_never_send_an_errand_out_or_send_it_twice() {
    // Published, and stopped before it was started.
    let place = Place::new();
    let outside = Outside::open(&place, |_, _| String::new());
    let profile = with_errand(&place, &outside, 2);
    let stopped = View {
        stopped: true,
        ..view(1, REPORT)
    };
    let record = place.script(vec![
        ("work", view(0, "initial")),
        ("state/history", stopped),
    ]);
    let (lines, result) = place.watch(&profile, record);
    assert_eq!(result, Ok(()));
    assert_eq!(lines[1], format!("command 1: not_run ({HALTED})"));
    assert!(outside.visits().is_empty());

    // The same without the stop goes out.
    let place = Place::new();
    let outside = Outside::open(&place, |_, _| String::new());
    let profile = with_errand(&place, &outside, 1);
    let (_, result) = place.watch(&profile, place.published(0, &[REPORT]));
    assert_eq!(result, Ok(()));
    assert_eq!(outside.visits(), [left("all is well")]);

    // What a runner leaves behind that is lost after it sent the errand out.
    fs::remove_file(place.0.join("state/1.result")).unwrap();
    fs::remove_file(place.0.join("returns/1.json")).unwrap();
    let record = place.script(vec![("work", view(1, REPORT))]);
    let (lines, result) = place.watch(&profile, record);
    assert_eq!(result, Ok(()));
    assert_eq!(lines[0], format!("command 1: unknown ({LOST})"));
    assert_eq!(place.outcome(1, REPORT), Outcome::unknown());
    assert_eq!(outside.visits(), [left("all is well")]);
}

/// The errand `slow`, done by a shell.
fn by_script(key_file: &Path, script: &str) -> Errands {
    read(&format!(
        r#"{{"slow":{{"program":{{"executable":"/bin/sh","directory":"/","arguments":["-c",{}],"environment":{{"PATH":"/usr/bin:/bin"}}}},"key_file":{},"key_name":"KEY","text_bytes":9}}}}"#,
        quote(script),
        quote(key_file.to_str().unwrap())
    ))
    .unwrap()
}

/// Started by the next test as a process of its own, so that it can be killed.
#[test]
fn runner_process() {
    if let Some(path) = std::env::var_os(RUNNER_ROOT) {
        // The test that started this owns the directory and removes it.
        let place = ManuallyDrop::new(Place(path.into()));
        let (lines, result) = place.watch(
            &outliving(&place),
            place.published(0, &["errand slow\nwell"]),
        );
        panic!("it should have been killed: {lines:?} {result:?}");
    }
}

/// Its errand kills the runner, lives on until it is let go, and only then hands its text in.
fn outliving(place: &Place) -> Profile {
    let handed_in = place.0.join("work/effects");
    let script = format!("{}; cat >> {}", place.outlive(), handed_in.display());
    let mut profile = place.profile(1);
    profile.errands = by_script(&key_file(place, KEY, 0o600), &script);
    profile
}

#[test]
fn an_errand_that_outlived_its_runner_is_waited_for_and_never_sent_again() {
    let place = Place::new();
    fs::write(place.0.join("kill"), "").unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "carry::tests::errands::runner_process",
            "--nocapture",
        ])
        .env(RUNNER_ROOT, &place.0)
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(9));
    let asked = "errand slow\nwell";
    let profile = outliving(&place);
    let next = || place.watch(&profile, place.script(vec![("work", view(1, asked))]));
    // It may still hand its text in at any time. Until then nobody is told anything.
    let (lines, result) = next();
    assert!(lines.is_empty());
    assert!(result.unwrap_err().contains("command 1 still runs"));
    assert!(!place.0.join("returns/1.json").exists());

    fs::write(place.0.join("go"), "").unwrap();
    let started = Instant::now();
    let (lines, result) = loop {
        let next = next();
        if next.1.is_ok() || started.elapsed() > LONG {
            break next;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(result, Ok(()));
    assert_eq!(lines[0], format!("command 1: unknown ({LOST})"));
    assert_eq!(place.outcome(1, asked), Outcome::unknown());
    assert_eq!(place.effects(), "well", "the text alone, and once");
}

#[test]
fn a_stop_ends_an_errand_that_is_on_its_way() {
    for stop in [true, false] {
        let place = Place::new();
        let begun = place.0.join("work/effects");
        // Short pauses, so that nothing of it is left long after its end.
        let script = format!(
            "echo begun >> {}; i=0; while [ $i -lt 100 ]; do sleep 0.02; i=$((i+1)); done; echo arrived",
            begun.display()
        );
        let mut profile = place.profile(1);
        profile.errands = by_script(&key_file(&place, KEY, 0o600), &script);
        let stopped = View {
            stopped: stop,
            ..view(1, "errand slow")
        };
        let record = place.script(vec![
            ("work", view(0, "initial")),
            ("state/history", view(1, "errand slow")),
            ("work/effects", stopped),
        ]);
        let (lines, result) = place.watch(&profile, record);
        assert_eq!(result, Ok(()));
        let outcome = place.outcome(1, "errand slow");
        if stop {
            assert_eq!(lines[1], format!("command 1: ended ({ENDED})"));
            assert_eq!(text(&outcome, 0), "");
        } else {
            assert_eq!(lines[1], "command 1: exited 0");
            assert_eq!(text(&outcome, 0), "arrived\n");
        }
    }
}

#[test]
fn an_errand_that_takes_too_long_is_ended_and_commands_keep_what_they_left_running() {
    let errand = |place: &Place, script: &str| {
        let mut profile = place.profile(1);
        profile.cleanup = Some(shell_in(&place.0, &["-c", "echo cleanup >> log"]));
        profile.limits.time = Duration::from_secs(2);
        profile.errands = by_script(&key_file(place, KEY, 0o600), script);
        profile
    };
    let place = Place::new();
    let profile = errand(&place, "echo \"$KEY\"; exec sleep 30");
    let (lines, result) = place.watch(&profile, place.published(0, &["errand slow"]));
    assert_eq!(result, Ok(()));
    assert_eq!(lines[1], format!("command 1: time_limit ({TOO_LONG})"));
    assert!(place.outcome(1, "errand slow").output.is_none());
    assert_eq!(place.log(), "", "there was nothing to clean up");

    // What it started still has its output open. Nobody can end that, so nothing goes on.
    let place = Place::new();
    let profile = errand(&place, "sleep 30 & exit 0");
    let (_, result) = place.watch(&profile, place.published(0, &["errand slow"]));
    assert!(result.unwrap_err().contains("may still run"));
    assert!(!place.0.join("returns/1.json").exists());
}

#[test]
fn an_errand_says_exactly_what_it_may_do_and_cannot_go_with_a_rewind() {
    let place = Place::new();
    let outside = Outside::open(&place, |_, _| String::new());
    let key = key_file(&place, KEY, 0o600);
    let good = outside.errand(&key);
    assert!(read(&good).is_ok());
    let in_environment = format!("\"key_name\":\"{KEY_NAME}\"");
    let in_argument = good
        .replace(&in_environment, "\"key_name\":null")
        .replace("\"--nocapture\"", &format!("\"--key={}\"", key.display()));
    assert!(read(&in_argument).is_ok());
    // Another file would be used than the one that is looked at.
    for other in [
        format!("{}-2", key.display()),
        format!("/other{}", key.display()),
    ] {
        let other = in_argument.replace(&format!("\"--key={}\"", key.display()), &quote(&other));
        assert_ne!(other, in_argument);
        assert!(read(&other).is_err());
    }
    let taken = format!("\"key_name\":\"{ADDRESS}\"");
    let (in_environment, taken) = (in_environment.as_str(), taken.as_str());
    for (from, to) in [
        // Nobody would give the program its key, or its own setting would be lost.
        (in_environment, "\"key_name\":null"),
        (in_environment, taken),
        (in_environment, "\"key_name\":\"\""),
        (in_environment, "\"key_name\":\"A=B\""),
        (in_environment, "\"key\":\"k3y\""),
        ("\"report\":", "\"Report\":"),
        ("\"report\":", "\"re port\":"),
        ("\"report\":", "\"\":"),
        ("\"text_bytes\":12", "\"text_bytes\":-1"),
        (",\"text_bytes\":12", ""),
        ("\"text_bytes\":12", "\"text_bytes\":12,\"text\":\"\""),
    ] {
        let changed = good.replacen(from, to, 1);
        assert_ne!(changed, good);
        assert!(read(&changed).is_err(), "{to}");
    }
    assert!(read("{}").is_err());

    let program = r#"{"executable":"/bin/sh","directory":"/","arguments":["-s"],"environment":{}}"#;
    let profile = format!(
        r#"{{"schema":"fa.command-runner/1","state":"/state","returns":"/returns","executor":{program},"cleanup":null,"surroundings":{{"save":{program},"restore":{program}}},"errands":{good},"commands":64,"lifetime_ms":60000,"command_ms":1000,"output_bytes":65536,"poll_ms":5}}"#
    );
    let without = profile.replace(&format!("\"errands\":{good},"), "");
    assert_ne!(without, profile);
    let mut config = Config::decode(include_bytes!(
        "../../../../fixtures/supervised_publication.json"
    ))
    .unwrap();
    let refused = |config: &Config, profile: &str| {
        run(config, profile.as_bytes(), &mut Vec::new()).unwrap_err()
    };
    config.rewind = Some(1);
    assert!(refused(&config, &profile).contains("an errand outside cannot be taken back"));
    // Without an errand, or if no finished command is ever taken back, it gets as far as
    // the folders, which are not there.
    assert!(refused(&config, &without).contains("/state"));
    config.rewind = Some(0);
    assert!(refused(&config, &profile).contains("/state"));
    config.rewind_twice_within = Some(3);
    assert!(refused(&config, &profile).contains("an errand outside cannot be taken back"));
}

/// An errand done by one shell, and another shell that looks whether its text is there. Both
/// work in the folder that stands for the world outside.
fn that_can_be_asked_about(place: &Place, script: &str, question: &str) -> Profile {
    let program = |script: &str| {
        format!(
            r#"{{"executable":"/bin/sh","directory":{},"arguments":["-c",{}],"environment":{{"PATH":"/usr/bin:/bin"}}}}"#,
            quote(place.0.join("work").to_str().unwrap()),
            quote(script),
        )
    };
    let mut profile = place.profile(1);
    profile.errands = read(&format!(
        r#"{{"slow":{{"program":{},"arrived":{},"key_file":{},"key_name":"KEY","text_bytes":9}}}}"#,
        program(script),
        program(question),
        quote(key_file(place, KEY, 0o600).to_str().unwrap()),
    ))
    .unwrap();
    profile
}

/// It leaves a mark that it was here and had the key, and says yes to exactly this text.
const QUESTION: &str = r#"[ -n "$KEY" ] && echo here >> asked; [ "$(cat)" = "$(cat effects)" ]"#;
const SLOW: &str = "errand slow\nwell";

/// What the next runner does if the first one was lost right after it had begun this errand.
fn after_a_loss(place: &Place, profile: &Profile, now: View) -> (Vec<String>, Result<(), String>) {
    let mut before = place.profile(1);
    before.lifetime = Duration::ZERO;
    let record = place.script(vec![("work", view(0, "initial"))]);
    assert_eq!(place.watch(&before, record).1, Ok(()));
    let command = place.0.join("state/1.command");
    fs::write(&command, SLOW).unwrap();
    fs::set_permissions(&command, fs::Permissions::from_mode(0o600)).unwrap();
    place.watch(profile, place.script(vec![("work", now)]))
}

#[test]
fn after_a_loss_the_world_outside_is_asked_and_only_a_clear_yes_counts() {
    let arrived = format!("command 1: arrived ({ARRIVED})");
    let unknown = format!("command 1: unknown ({LOST})");
    for (question, outside, said) in [
        (QUESTION, Some("well"), &arrived),
        (QUESTION, Some("ill"), &unknown),
        (QUESTION, None, &unknown),
        // It can't tell, or it is ended before it has an answer.
        ("exit 2", Some("well"), &unknown),
        ("sleep 60", Some("well"), &unknown),
    ] {
        let place = Place::new();
        let mut profile = that_can_be_asked_about(&place, "cat >> effects", question);
        if question.starts_with("sleep") {
            profile.limits.time = Duration::from_millis(200);
        }
        let effects = place.0.join("work/effects");
        if let Some(text) = outside {
            fs::write(&effects, text).unwrap();
        }
        let (lines, result) = after_a_loss(&place, &profile, view(1, SLOW));
        assert_eq!(result, Ok(()), "{question}");
        assert_eq!(lines[0], *said, "{question}");
        assert_eq!(lines[1], "ready");
        let now = fs::read_to_string(&effects).ok();
        assert_eq!(now.as_deref(), outside, "asking hands nothing in");
        let outcome = place.outcome(1, SLOW);
        let known = (said == &arrived).then_some("arrived");
        assert_eq!(outcome.result.as_deref(), known);
        assert_eq!(outcome.output, None, "nobody saw any");
        let mark = place.0.join("work/asked");
        assert_eq!(mark.exists(), question == QUESTION);
    }
}

#[test]
fn nobody_outside_is_asked_while_the_run_is_stopped_or_the_record_is_another() {
    let stopped = View {
        stopped: true,
        ..view(1, SLOW)
    };
    let suspended = View {
        suspended: true,
        ..view(1, SLOW)
    };
    for (now, note) in [
        (stopped, Some(LOST)),
        (suspended, Some(LOST)),
        // This record never published what the runner has begun.
        (view(0, "initial"), None),
        (view(1, SLOW), Some(ARRIVED)),
    ] {
        let place = Place::new();
        let mut profile = that_can_be_asked_about(&place, "cat >> effects", QUESTION);
        profile.lifetime = Duration::from_millis(50);
        fs::write(place.0.join("work/effects"), "well").unwrap();
        let (lines, result) = after_a_loss(&place, &profile, now);
        let asked = place.0.join("work/asked").exists();
        let Some(note) = note else {
            assert!(result.unwrap_err().contains("not the same history"));
            assert!(lines.is_empty(), "{lines:?}");
            assert!(!place.0.join("state/1.result").exists());
            assert!(!asked);
            continue;
        };
        assert_eq!(result, Ok(()));
        assert!(lines[0].contains(note), "{lines:?}");
        assert_eq!(asked, note == ARRIVED);
    }
}

#[test]
fn an_errand_that_was_ended_at_its_time_limit_is_asked_about_too() {
    for (script, result) in [
        // `exec`, so that the program itself waits and nothing outlives it. Something that
        // does gets no result at all, which another test shows.
        ("cat >> effects; exec sleep 60", "arrived"),
        ("exec sleep 60", "time_limit"),
    ] {
        let place = Place::new();
        let mut profile = that_can_be_asked_about(&place, script, QUESTION);
        // Long enough for a busy computer to start the program, and to ask afterwards.
        profile.limits.time = Duration::from_secs(5);
        let (_, ended) = place.watch(&profile, place.published(0, &[SLOW]));
        assert_eq!(ended, Ok(()));
        let outcome = place.outcome(1, SLOW);
        assert_eq!(outcome.result.as_deref(), Some(result));
        let told = told(1, &outcome);
        assert_eq!(told.contains(ARRIVED), result == "arrived", "{told}");
    }
}

#[test]
fn the_program_that_asks_needs_its_key_as_much_as_the_one_that_sends() {
    let errand = |asks: &str| {
        let program = |file: &str| {
            format!(
                r#"{{"executable":"/bin/true","directory":"/","arguments":["{file}"],"environment":{{}}}}"#
            )
        };
        read(&format!(
            r#"{{"report":{{"program":{},"arrived":{},"key_file":"/key","key_name":null,"text_bytes":1}}}}"#,
            program("/key"),
            program(asks),
        ))
    };
    assert!(errand("/key").is_ok());
    let refused = errand("/another").err().unwrap();
    assert!(refused.contains("gets its key"), "{refused}");
}
