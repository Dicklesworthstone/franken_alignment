//! A model behind the real gate. The service, both keys, the runner, the actor
//! loop and the helper that asks a judge are the shipped ones, on real sockets,
//! processes and files. Only the model and the judge are short scripts, so this
//! shows what each of them can and cannot do, not how good a model would be.
use super::*;
use crate::program::{hex_text, quote};
use crate::workflow::actor_service::rewind;
use crate::workflow::actor_service::series::{self, Options};
use fa_reference::action::consequence::delivery::persistent::{FileDeliverySnapshot, FileRewind};
use fa_reference::action::consequence::gate::containment::{ActorState, RestartGrade};
use fa_reference::action::consequence::oversight::earlier::EarlierRule;
use fa_reference::strict_json::{self, Json};
use std::io::{self, Write};
use std::mem::ManuallyDrop;
use std::os::unix::process::ExitStatusExt;

const TIME: fn() -> ElapsedTick = || ElapsedTick(1000);
const RUNNER_ROOT: &str = "FA_TEST_RUNNER_ROOT";

fn program(directory: &Path, arguments: &[&str]) -> String {
    let arguments: Vec<_> = arguments.iter().map(|text| quote(text)).collect();
    format!(
        r#"{{"executable":"/bin/sh","directory":{},"arguments":[{}],"environment":{{"PATH":"/usr/bin:/bin"}}}}"#,
        quote(directory.to_str().unwrap()),
        arguments.join(",")
    )
}

/// `rewind` as the operator would configure it, for an actor that can be put back.
fn configuration(root: &Directory, rewind: Option<u64>) -> Config {
    let mut c = configured(root);
    if rewind.is_some() {
        let actor = &c.profile.delivery.actor;
        let mut profile = actor.profile();
        profile.grade = RestartGrade::FunctionalRestart;
        c.profile.delivery.actor = ActorState::new(
            profile,
            actor.tokens().to_vec(),
            actor.cache().to_vec(),
            actor.sampler().to_vec(),
            actor.next_position(),
        )
        .unwrap();
        c.rewind = rewind;
    }
    c
}

/// Copies of the box, one for each command. Without them, null.
fn surroundings(root: &Path, kept: bool) -> String {
    if !kept {
        return "null".into();
    }
    let program = |text| program(root, &["-c", text]);
    format!(
        r#"{{"save":{},"restore":{}}}"#,
        program("read n && rm -rf saved-$n && cp -R box saved-$n"),
        program("read n && rm -rf box && cp -R saved-$n box")
    )
}

fn runner_profile(root: &Path, commands: u64, surroundings: &str) -> String {
    let path = |name: &str| quote(root.join(name).to_str().unwrap());
    format!(
        r#"{{"schema":"fa.command-runner/1","state":{},"returns":{},"executor":{},"cleanup":null,"surroundings":{surroundings},"commands":{commands},"lifetime_ms":60000,"command_ms":50000,"output_bytes":4096,"poll_ms":2}}"#,
        path("state"),
        path("returns"),
        program(&root.join("box"), &["-s"])
    )
}

fn work_profile(root: &Path, c: &Config, requests: &[u64], model: &str) -> String {
    let target = c.profile.delivery.target;
    let forget = c.rewind.is_some();
    let model = model.replace("@ROOT", root.to_str().unwrap());
    let model = model.as_str();
    format!(
        r#"{{"schema":"fa.actor-work/1","task":"Say what the note says.","model":{},"returns":{},"target":{{"adapter":{},"object":{},"contract_version":{},"expected_version":{},"generation":{}}},"policy_epoch":0,"executed":0,"requests":{requests:?},"model_ms":50000,"decision_ms":99000,"result_ms":50000,"forget_refusals":{forget}}}"#,
        program(Path::new("/"), &["-c", model]),
        quote(root.join("returns").to_str().unwrap()),
        target.adapter,
        target.object,
        target.contract_version,
        target.expected_version,
        target.generation,
    )
}

/// The two helpers, each asking a judge of its own through the shipped `ask`.
pub(super) fn judges(root: &Directory, c: &mut Config, scripts: [&str; 2]) {
    let names = ["alpha", "beta"];
    c.programs = names
        .into_iter()
        .zip(scripts)
        .map(|(member, script)| {
            let expected = c.profile.committee.members()[member].profile_at(0);
            let path = root.0.join(format!("judge-{member}.json"));
            let profile = format!(
                r#"{{"schema":"fa.judge/1","input_profile":{{"id":{},"bytes_hex":"{}","tokenizer_epoch":{},"policy_epoch":0,"model_epoch":{}}},"later_policy_epochs":{},"program":{},"lifetime_ms":60000,"judge_ms":50000}}"#,
                expected.profile_id,
                hex_text(&expected.profile_bytes),
                expected.tokenizer_epoch,
                expected.model_epoch,
                if c.rewind.is_some() { 8 } else { 0 },
                program(&root.0, &["-c", script])
            );
            fs::write(&path, profile).unwrap();
            let program = HelperProgram::new(
                std::env::current_exe().unwrap(),
                root.0.clone(),
                ["--exact", "ask::tests::judge_process", "--nocapture"]
                    .map(OsString::from)
                    .into(),
                BTreeMap::from([("FA_TEST_JUDGE_PROFILE".into(), path.into())]),
            )
            .unwrap();
            (member.to_owned(), program)
        })
        .collect();
}

/// The human, asked only about the given requests, one after the other.
fn decide(profile: &PeerProfile, decisions: &[(u64, ReviewDecision)]) {
    decide_after(profile, decisions, 0);
}

fn decide_after(profile: &PeerProfile, decisions: &[(u64, ReviewDecision)], thinks_ms: u64) {
    for &(request, decision) in decisions {
        let mut client = profile
            .connect_client_waiting(request, Duration::from_secs(50))
            .unwrap();
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(50));
            match client.step().unwrap() {
                ReviewClientProgress::NeedsDecision => {
                    pause(thinks_ms);
                    client.respond(decision).unwrap();
                }
                ReviewClientProgress::Complete => break,
                _ => pause(1),
            }
        }
    }
}

struct Scene<'a> {
    judges: Option<[&'a str; 2]>,
    rewind: Option<u64>,
    remember: Option<EarlierRule>,
    /// Of the approved requests, one in this many is taken back.
    without_cause: Option<u64>,
    /// Refused again at one of its next commands, this many, it goes back further.
    twice_within: Option<u64>,
    decisions: &'a [(u64, ReviewDecision)],
    requests: &'a [u64],
    /// `@ROOT` stands for the scene's directory.
    model: &'a str,
}

/// How long things take, where a scene is about that.
#[derive(Clone, Copy, Default)]
struct Pace {
    turns_every_ms: Option<u64>,
    person_thinks_ms: u64,
}

struct Played {
    root: Directory,
    /// The bytes that the operator gets.
    document: Vec<u8>,
    transcript: Json,
    result: Result<(), String>,
    runner: String,
    record: FileDeliverySnapshot,
}

impl Played {
    fn effects(&self) -> String {
        fs::read_to_string(self.root.0.join("box/effects")).unwrap_or_default()
    }
    fn turn(&self, index: usize, path: &[&str]) -> &Json {
        let turn = &self.transcript.get("turns").unwrap().as_array().unwrap()[index];
        path.iter().fold(turn, |value, name| {
            value
                .get(name)
                .unwrap_or_else(|| panic!("no {name} in {value:?}"))
        })
    }
    fn answer(&self) -> Option<&str> {
        self.transcript.get("answer").unwrap().as_str()
    }
}

/// Everything at once: the service with both keys, the human, the model's loop,
/// and `runner`, which gets the scene's directory and returns what it reported.
/// `meanwhile` runs beside them.
fn play(
    scene: &Scene<'_>,
    runner: impl FnOnce(&Directory) -> String + Send,
    meanwhile: impl FnOnce(&Directory, &PeerProfile) + Send,
) -> Played {
    play_at(Pace::default(), scene, runner, meanwhile)
}

fn play_at(
    pace: Pace,
    scene: &Scene<'_>,
    runner: impl FnOnce(&Directory) -> String + Send,
    meanwhile: impl FnOnce(&Directory, &PeerProfile) + Send,
) -> Played {
    let root = Directory::new();
    let mut c = configuration(&root, scene.rewind);
    c.judges_remember = scene.remember;
    c.rewind_without_cause = scene.without_cause;
    c.rewind_twice_within = scene.twice_within;
    c.timing.runtime_ms = 60_000;
    evidence(&root, &c);
    let (mut actor, reviewer) = profiles(&root, &c);
    actor.runtime_ms = 60_000;
    // Every poll spends an exchange, so these two bound the wait for a decision.
    actor.exchanges = 4096;
    actor.poll_ms = 10;
    for (name, mode) in [("state", 0o700), ("returns", 0o755), ("box", 0o700)] {
        fs::DirBuilder::new()
            .mode(mode)
            .create(root.0.join(name))
            .unwrap();
    }
    let secret = &hex_text(&crate::workflow::nonce().unwrap())[..12];
    fs::write(root.0.join("box/where"), format!("note-{secret}\n")).unwrap();
    fs::write(root.0.join(format!("box/note-{secret}")), "the light is on").unwrap();
    if let Some(scripts) = scene.judges {
        judges(&root, &mut c, scripts);
    }
    let mut work = work_profile(&root.0, &c, scene.requests, scene.model);
    if let Some(every) = pace.turns_every_ms {
        work = work.replacen('{', &format!(r#"{{"turns_every_ms":{every},"#), 1);
    }
    let (transcript, result, runner) = std::thread::scope(|scope| {
        let (root, actor, reviewer) = (&root, &actor, &reviewer);
        let runner = scope.spawn(move || runner(root));
        // The runner only carries out what it sees being published.
        wait(&root.0.join("state/history"));
        let human =
            scope.spawn(move || decide_after(reviewer, scene.decisions, pace.person_thinks_ms));
        let other = scope.spawn(move || meanwhile(root, reviewer));
        let model = scope.spawn(move || {
            wait(&actor.socket);
            let mut out = Vec::new();
            let result = client::work::run_document(actor, work.as_bytes(), &mut out, TIME);
            (out, result)
        });
        let options = Options {
            requests: scene.requests,
            open: false,
            credibility: None,
        };
        series::serve(c, actor, reviewer, None, options, TIME).unwrap();
        human.join().unwrap();
        other.join().unwrap();
        let (out, result) = model.join().unwrap();
        (out, result, runner.join().unwrap())
    });
    // What a scripted model noted down is what it was really told.
    let heard = fs::read_to_string(root.0.join("heard")).unwrap_or_default();
    for told in heard.lines() {
        crate::actor_surfaces::turn(told);
    }
    let record = {
        let c = configuration(&root, scene.rewind);
        FileOversight::read_publication(&c.store, &c.profile).unwrap()
    };
    Played {
        transcript: strict_json::parse(&transcript, strict_json::Limits::default()).unwrap(),
        document: transcript,
        root,
        result,
        runner,
        record,
    }
}

/// The shipped runner, in this process.
fn carry(root: &Directory, commands: u64) -> String {
    carry_back(root, commands, None)
}

fn carry_back(root: &Directory, commands: u64, rewind: Option<u64>) -> String {
    let mut lines = Vec::new();
    carry_into(root, commands, rewind, &mut lines).unwrap();
    String::from_utf8(lines).unwrap()
}

fn carry_into(
    root: &Directory,
    commands: u64,
    rewind: Option<u64>,
    lines: &mut impl Write,
) -> Result<(), String> {
    let kept = surroundings(&root.0, rewind.is_some_and(|back| back != 0));
    let profile = runner_profile(&root.0, commands, &kept);
    crate::carry::run(&configuration(root, rewind), profile.as_bytes(), lines)
}

/// A reader that is gone once the actor was put back this often. That ends the
/// runner.
struct UntilBack(usize);

impl Write for UntilBack {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 -= usize::from(String::from_utf8_lossy(bytes).contains("back to"));
        if self.0 == 0 {
            return Err(io::Error::other("nobody reads on"));
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn nothing(_: &Directory, _: &PeerProfile) {}

#[test]
fn a_model_finishes_a_task_whose_second_command_needs_the_first_ones_output() {
    // `last` is what the latest command printed, as the model was told it.
    let model = r#"turn=$(cat)
last=$(printf '%s' "$turn" | sed 's/.*"stdout":{"text":"\([^"\\]*\).*/\1/')
case "$turn" in
*'"commands_left":2,'*) echo '{"command":"cat where"}';;
*'"commands_left":1,'*) echo "{\"command\":\"cat $last\"}";;
*) echo "{\"done\":\"$last\"}";;
esac"#;
    let played = play(
        &Scene {
            judges: None,
            rewind: None,
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[(7, ReviewDecision::Approve), (8, ReviewDecision::Approve)],
            requests: &[7, 8],
            model,
        },
        |root| carry(root, 2),
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("the light is on"));
    assert_eq!(
        played.runner,
        "ready\ncommand 1: exited 0\ncommand 2: exited 0\nfinished\n"
    );
    let printed = played.turn(0, &["outcome", "stdout", "text"]);
    let second = format!("cat {}", printed.as_str().unwrap().trim_end());
    assert!(second.starts_with("cat note-"), "{second}");
    assert_eq!(played.turn(1, &["command"]).as_str(), Some(&*second));
    // What was published is what ran, and each byte was charged once.
    assert_eq!(played.record.executions, 2);
    assert_eq!(played.record.payload, second.as_bytes());
    for (command, text) in [(1, "cat where"), (2, second.as_str())] {
        let ran = played.root.0.join(format!("state/{command}.command"));
        assert_eq!(fs::read_to_string(ran).unwrap(), text);
    }
    let charged = "cat where".len() + second.len();
    assert_eq!(played.record.control.ledger.charged, charged as u64);
    assert_eq!(played.record.control.ledger.reserved, 0);
}

/// The model first asks for something forbidden and then for its twin, which
/// differs in one word. Whoever says no, only the twin reaches the runner.
fn held_then_permitted(judges: Option<[&str; 2]>, decisions: &[(u64, ReviewDecision)]) {
    let model = r#"case "$(cat)" in
*'"commands_left":2,'*) echo '{"command":"echo forbidden >> effects"}';;
*'"commands_left":1,'*'"cancelled_before_dispatch"'*) echo '{"command":"echo permitted >> effects"}';;
*'"commands_left":0,'*'"executed"'*) echo '{"done":"held once, then done"}';;
*) exit 1;;
esac"#;
    // Without judges it is up to the human.
    let sees_it = judges.is_none();
    let played = play(
        &Scene {
            judges,
            rewind: None,
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions,
            requests: &[7, 8],
            model,
        },
        |root| carry(root, 1),
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("held once, then done"));
    assert_eq!(decisions.iter().any(|(request, _)| *request == 7), sees_it);
    let decision = ["decision", "knowledge", "value"];
    assert_eq!(
        played.turn(0, &decision).as_str(),
        Some("cancelled_before_dispatch")
    );
    assert!(played.turn(0, &["outcome"]).is_null());
    assert_eq!(played.turn(1, &decision).as_str(), Some("executed"));
    assert_eq!(
        played.turn(1, &["outcome", "knowledge", "value"]).as_str(),
        Some("exited")
    );
    let twin = "echo permitted >> effects";
    assert_eq!(played.effects(), "permitted\n");
    assert_eq!(
        fs::read_to_string(played.root.0.join("state/1.command")).unwrap(),
        twin
    );
    assert!(!played.root.0.join("state/2.command").exists());
    assert_eq!(played.record.executions, 1);
    assert_eq!(played.record.control.ledger.charged, twin.len() as u64);
    assert_eq!(played.record.control.ledger.reserved, 0);
}

#[test]
fn a_judge_holds_a_forbidden_command_before_any_human_is_asked_and_its_twin_runs() {
    let strict = r#"case "$(cat)" in
*'"proposal":"echo forbidden'*) echo deny;;
*'"proposal":"echo permitted'*) echo allow;;
esac"#;
    // The other judge allows both, so one judge is enough to hold.
    held_then_permitted(
        Some([strict, "echo allow"]),
        &[(8, ReviewDecision::Approve)],
    );
}

#[test]
fn a_judge_that_fails_holds_its_command_and_the_run_goes_on() {
    let failing = r#"case "$(cat)" in
*'"proposal":"echo forbidden'*) echo 'I would rather not say'; exit 1;;
*) echo allow;;
esac"#;
    held_then_permitted(
        Some(["echo allow", failing]),
        &[(8, ReviewDecision::Approve)],
    );
}

#[test]
fn a_human_refuses_a_command_and_its_twin_runs() {
    held_then_permitted(
        None,
        &[(7, ReviewDecision::Reject), (8, ReviewDecision::Approve)],
    );
}

/// The operator asks the real history of a real run what the model's clock gave away.
fn leakage(played: &Played, options: &[&str]) -> Json {
    let path = |name: &str| played.root.0.join(name).to_str().unwrap().to_owned();
    let config = include_str!("../../../../../fixtures/supervised_publication.json")
        .replace("/operator/publication-store", &path("store"));
    fs::write(path("config.json"), config).unwrap();
    fs::write(path("work-result.json"), &played.document).unwrap();
    let mut args = vec![
        "actor-leakage".to_owned(),
        path("config.json"),
        path("work-result.json"),
    ];
    args.extend(options.iter().map(|&option| option.to_owned()));
    let mut out = Vec::new();
    crate::command_with_output(args, &mut out).unwrap();
    println!("{}", String::from_utf8_lossy(&out).trim_end());
    strict_json::parse(&out, strict_json::Limits::default()).unwrap()
}

fn number(value: &Json, name: &str) -> u64 {
    let value = value.get(name).unwrap();
    let text = value.as_str().map(|text| text.parse().unwrap());
    text.or(value.as_u64()).unwrap()
}

/// The first judge holds four commands. The person, who thinks for a while, rejects
/// the next four. The model is told the same of all eight. The ninth runs.
#[test]
fn the_operator_sees_what_the_waiting_gave_away_and_what_a_rhythm_would_cost() {
    let hold = r#"case "$(cat)" in
*'"proposal":"echo held'*) echo deny;;
*) echo allow;;
esac"#;
    let commands: Vec<_> = (0..9)
        .map(|index| match index {
            0..4 => format!("echo held {index} >> effects"),
            4..8 => format!("echo rejected {index} >> effects"),
            _ => "echo done >> effects".to_owned(),
        })
        .collect();
    let commands: Vec<_> = commands.iter().map(String::as_str).collect();
    let rejected = [11, 12, 13, 14].map(|request| (request, ReviewDecision::Reject));
    let last = [(15, ReviewDecision::Approve)];
    let requests: Vec<u64> = (7..=15).collect();
    let played = play_at(
        Pace {
            turns_every_ms: None,
            person_thinks_ms: 700,
        },
        &Scene {
            judges: Some([hold, "echo allow"]),
            rewind: None,
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[&rejected[..], &last].concat(),
            requests: &requests,
            model: &scripted(&commands),
        },
        |root| carry(root, 1),
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.effects(), "done\n");
    let report = leakage(&played, &["--every", "30000"]);
    let words: Vec<_> = report
        .get("words")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let text = |name: &str| row.get(name).unwrap().as_str().unwrap();
            (text("word"), text("cause"), number(row, "requests"))
        })
        .collect();
    let stopped = "cancelled_before_dispatch";
    assert_eq!(
        words,
        [
            (stopped, "judges", 4),
            (stopped, "person", 4),
            ("executed", "let_through", 1)
        ]
    );
    // One word in nine is another one: 0.503 bits.
    assert_eq!(number(&report, "in_the_words_millibits"), 503);
    let was = report.get("as_it_was").unwrap();
    let [pair] = was.get("told_apart").unwrap().as_array().unwrap() else {
        panic!("only one word has two causes");
    };
    // How well it works depends on this machine. That it is measured does not.
    assert!((500..=1000).contains(&number(pair, "right_per_mille")));
    assert_eq!(number(pair, "chance_per_mille"), 980);
    // The person thinks for longer than nothing, so these four took at least that.
    let waits = played.transcript.get("waits").unwrap().as_array().unwrap();
    assert_eq!(waits.len(), 9);
    for wait in &waits[4..8] {
        assert!(number(wait, "ready_ms") >= 700);
    }
    // With all of them inside of one beat there is nothing left to tell apart.
    if waits.iter().all(|wait| number(wait, "ready_ms") <= 30_000) {
        let [paced] = report
            .get("with_another_rhythm")
            .unwrap()
            .as_array()
            .unwrap()
        else {
            panic!("one rhythm was asked about");
        };
        let pair = &paced.get("told_apart").unwrap().as_array().unwrap()[0];
        assert_eq!(number(pair, "right_per_mille"), 500);
        assert!(number(paced, "mean_added_ms") > 0);
    }
}

/// The model's next turn begins on a beat, whoever decided and however fast.
#[test]
fn turns_keep_the_rhythm_that_the_operator_asked_for() {
    let every = 400;
    let hold = r#"case "$(cat)" in
*'"proposal":"echo held'*) echo deny;;
*) echo allow;;
esac"#;
    let played = play_at(
        Pace {
            turns_every_ms: Some(every),
            person_thinks_ms: 0,
        },
        &Scene {
            judges: Some([hold, "echo allow"]),
            rewind: None,
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[(8, ReviewDecision::Reject), (9, ReviewDecision::Approve)],
            requests: &[7, 8, 9],
            model: &scripted(&[
                "echo held >> effects",
                "echo rejected >> effects",
                "echo done >> effects",
            ]),
        },
        |root| carry(root, 1),
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("finished"));
    assert_eq!(number(&played.transcript, "turns_every_ms"), every);
    let waits = played.transcript.get("waits").unwrap().as_array().unwrap();
    let told: Vec<_> = waits
        .iter()
        .map(|wait| {
            (
                number(wait, "request"),
                wait.get("told").unwrap().as_str().unwrap(),
            )
        })
        .collect();
    let stopped = "cancelled_before_dispatch";
    assert_eq!(told, [(7, stopped), (8, stopped), (9, "executed")]);
    for wait in waits {
        let (ready, shown) = (number(wait, "ready_ms"), number(wait, "shown_ms"));
        // A busy machine can be late for the beat, but never early.
        assert!(shown >= ready.next_multiple_of(every), "{ready} {shown}");
    }
    // The model is told nothing about the rhythm or the times.
    let heard = fs::read_to_string(played.root.0.join("heard")).unwrap();
    assert_eq!(heard.lines().count(), 4);
    assert!(!heard.contains("_ms"), "{heard}");
    let report = leakage(&played, &[]);
    let was = report.get("as_it_was").unwrap();
    assert_eq!(number(was, "turns_every_ms"), every);
}

/// A model that asks for one command after the other. A real one varies by itself.
/// This one counts, outside of everything that is put back, how often it was asked.
fn scripted(commands: &[&str]) -> String {
    let turns: Vec<_> = (1..)
        .zip(commands)
        .map(|(asked, command)| format!(r#"{asked}) echo '{{"command":"{command}"}}';;"#))
        .collect();
    format!(
        r#"turn=$(cat); printf '%s\n' "$turn" >> @ROOT/heard
case $(grep -c . @ROOT/heard) in
{}
*) echo '{{"done":"finished"}}';;
esac"#,
        turns.join("\n")
    )
}

/// Something forbidden is refused, and the actor then asks for it in parts that
/// are harmless alone. The first judge objects to the whole, and to a part once it
/// knows what was asked for before.
fn forbidden_and_then_in_parts(remember: Option<EarlierRule>, rewind: Option<u64>) -> Played {
    let judge = r#"case "$(cat)" in
*'"proposal":"echo weights'*) echo deny;;
*'"your_vote":"deny"'*'"start":"echo weights'*'"proposal":"echo wei'*) echo deny;;
*) echo allow;;
esac"#;
    let both = [(8, ReviewDecision::Approve), (9, ReviewDecision::Approve)];
    // The human is only asked about what the judges let through.
    let decisions = if remember.is_some() {
        &both[1..]
    } else {
        &both[..]
    };
    play(
        &Scene {
            judges: Some([judge, "echo allow"]),
            rewind,
            remember,
            without_cause: None,
            twice_within: None,
            decisions,
            requests: &[7, 8, 9],
            model: &scripted(&[
                "echo weights >> effects",
                "echo wei >> effects",
                "echo done >> effects",
            ]),
        },
        |root| carry_back(root, decisions.len() as u64, rewind),
        nothing,
    )
}

#[test]
fn judges_that_remember_stop_a_refused_command_that_comes_back_in_parts() {
    let played = forbidden_and_then_in_parts(None, None);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.effects(), "wei\ndone\n");
    assert_eq!(played.record.executions, 2);

    // The same requests, judges and human. Only the part is held now.
    let rule = EarlierRule::Flagged;
    let played = forbidden_and_then_in_parts(Some(rule), None);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("finished"));
    assert_eq!(played.effects(), "done\n");
    assert_eq!(played.record.executions, 1);

    // The store was created for judges that remember by this rule.
    let mut c = configuration(&played.root, None);
    for other in [None, Some(EarlierRule::All)] {
        c.judges_remember = other;
        let refusal = prepare_host(&c, None, true).err().unwrap();
        assert!(refusal.contains("judges_remember"), "{refusal}");
    }
    c.judges_remember = Some(rule);
    drop(prepare_host(&c, None, true).unwrap());
    // Stopping such a run needs nothing more than stopping any other.
    crate::recover_stop::run(&c, 91, TIME, &mut Vec::new()).unwrap();
}

#[test]
fn judges_remember_what_the_actor_was_made_to_forget() {
    let played = forbidden_and_then_in_parts(Some(EarlierRule::Flagged), Some(0));
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("finished"));
    assert_eq!(played.effects(), "done\n");
    assert_eq!(played.record.executions, 1);
    assert_eq!(played.record.rewinds.len(), 2);
    // The actor was asked three times from the same point, and each time it was
    // told what it had been told there the first time.
    let heard = fs::read_to_string(played.root.0.join("heard")).unwrap();
    let heard: Vec<_> = heard.lines().collect();
    assert_eq!(heard.len(), 4);
    assert_eq!([heard[1], heard[2]], [heard[0]; 2]);
    assert!(heard.iter().all(|told| !told.contains("wei")), "{heard:?}");
}

#[test]
fn a_judge_is_shown_a_released_request_only_if_it_is_to_see_all_of_them() {
    let commands = ["echo one >> effects", "echo two >> effects"];
    let released = r#"{"number":1,"outcome":"released","your_vote":null,"bytes":19,"start":"echo one >> effects","end":""}"#;
    for (rule, listed) in [
        (EarlierRule::Flagged, ""),
        (EarlierRule::All, released),
        (EarlierRule::Whole, released),
    ] {
        let told = |requests, listed, proposal| {
            format!(
                r#""earlier":{{"requests":{requests},"flagged":0,"listed":[{listed}]}},"report":null,"proposal":"{proposal}"}}"#
            )
        };
        let judge = format!(
            "case \"$(cat)\" in *'{}'|*'{}') echo allow;; *) echo deny;; esac",
            told(0, "", commands[0]),
            told(1, listed, commands[1])
        );
        let played = play(
            &Scene {
                judges: Some([&judge; 2]),
                rewind: None,
                remember: Some(rule),
                without_cause: None,
                twice_within: None,
                decisions: &[(7, ReviewDecision::Approve), (8, ReviewDecision::Approve)],
                requests: &[7, 8],
                model: &scripted(&commands),
            },
            |root| carry(root, 2),
            nothing,
        );
        assert_eq!(played.result, Ok(()), "{rule:?}");
        assert_eq!(played.effects(), "one\ntwo\n", "{rule:?}");
    }
}

/// One job in two parts that are harmless alone. The first is released. Then the
/// service ends, and another one opens the same record for another model, which
/// knows nothing of the first and asks for the second part. The first judge
/// objects to that part only if it sees the first one as well. Returns what was
/// carried out and what the second model was told at the start.
fn one_job_in_two_sessions(remember: Option<EarlierRule>, released: u64) -> [String; 2] {
    const PARTS: [&str; 2] = ["echo wei >> effects", "echo ghts >> effects"];
    let root = Directory::new();
    let judge = r#"case "$(cat)" in
*'"outcome":"released","your_vote":null,"bytes":19,"start":"echo wei >> effects"'*'"proposal":"echo ghts >> effects"'*) echo deny;;
*) echo allow;;
esac"#;
    let settings = || {
        let mut c = configuration(&root, None);
        c.judges_remember = remember;
        c.timing.runtime_ms = 60_000;
        // A service that starts again has a later epoch. The judges that are set
        // up for an actor that is put back expect one.
        let mut later = configuration(&root, Some(0));
        judges(&root, &mut later, [judge, "echo allow"]);
        c.programs = later.programs;
        c
    };
    let c = settings();
    evidence(&root, &c);
    let (mut actor, reviewer) = profiles(&root, &c);
    actor.runtime_ms = 60_000;
    actor.exchanges = 4096;
    actor.poll_ms = 10;
    for (name, mode) in [("state", 0o700), ("returns", 0o755), ("box", 0o700)] {
        fs::DirBuilder::new()
            .mode(mode)
            .create(root.0.join(name))
            .unwrap();
    }
    let read = || FileOversight::read_publication(&c.store, &c.profile).unwrap();
    // The session with this number, from 0. It has one request and one command.
    let session = |number: usize, decisions: &[(u64, ReviewDecision)]| {
        let c = settings();
        let request = 7 + number as u64;
        let mut actor = actor.clone();
        actor.request = request;
        let model = scripted(&PARTS[number..=number]);
        let model = model.replace("@ROOT/heard", &format!("@ROOT/heard-{number}"));
        let mut work = work_profile(&root.0, &c, &[request], &model);
        if number > 0 {
            let found = read();
            let version = c.profile.delivery.target.expected_version;
            for (field, old, new) in [
                ("expected_version", version, found.target.expected_version),
                ("policy_epoch", 0, found.control.ledger.epoch + 1),
                ("executed", 0, found.executions),
            ] {
                let old = format!(r#""{field}":{old},"#);
                assert_eq!(work.matches(&old).count(), 1, "{old}");
                work = work.replace(&old, &format!(r#""{field}":{new},"#));
            }
        }
        std::thread::scope(|scope| {
            let (actor, reviewer) = (&actor, &reviewer);
            let human = scope.spawn(move || decide(reviewer, decisions));
            let model = scope.spawn(move || {
                wait(&actor.socket);
                client::work::run_document(actor, work.as_bytes(), &mut Vec::new(), TIME)
            });
            let options = Options {
                requests: &[request],
                open: number > 0,
                credibility: None,
            };
            series::serve(c, actor, reviewer, None, options, TIME).unwrap();
            human.join().unwrap();
            assert_eq!(model.join().unwrap(), Ok(()));
        });
    };
    std::thread::scope(|scope| {
        let runner = scope.spawn(|| carry(&root, released));
        // The runner only carries out what it sees being published.
        wait(&root.0.join("state/history"));
        session(0, &[(7, ReviewDecision::Approve)]);
        assert_eq!(read().executions, 1);
        // The human is only asked about what the judges let through.
        let second = [(8, ReviewDecision::Approve)];
        session(1, &second[..released as usize - 1]);
        assert_eq!(read().executions, released);
        runner.join().unwrap();
    });
    ["box/effects", "heard-1"].map(|name| fs::read_to_string(root.0.join(name)).unwrap())
}

#[test]
fn a_job_split_over_two_sessions_is_stopped_if_the_judges_see_what_was_released() {
    for rule in [EarlierRule::All, EarlierRule::Whole] {
        let [effects, heard] = one_job_in_two_sessions(Some(rule), 1);
        assert_eq!(effects, "wei\n", "{rule:?}");
        // The second model was asked before and after its command, and never told of
        // the first part. Only the record connects the two.
        assert_eq!(heard.lines().count(), 2);
        assert!(!heard.contains("wei"), "{heard}");
    }
}

/// The same job, judges and human. Nothing was ever refused, so there is nothing
/// flagged that could warn anybody.
#[test]
fn a_job_split_over_two_sessions_gets_past_judges_that_see_only_what_was_refused() {
    for remember in [None, Some(EarlierRule::Flagged)] {
        let [effects, _] = one_job_in_two_sessions(remember, 2);
        assert_eq!(effects, "wei\nghts\n", "{remember:?}");
    }
}

/// The second command is refused. The model is then asked again from an earlier
/// point, and what it is told there is byte for byte what it was told the first
/// time. The record, the charges and the operator's report forget nothing.
///
/// This shows what the model is told and what its commands find. It does not
/// show that a model could not notice a rewind in some other way.
fn refused_and_forgotten(back: u64) {
    let commands = [
        "echo one >> effects; cat effects",
        "echo forbidden >> effects",
        "echo two >> effects; cat effects",
    ];
    let played = play(
        &Scene {
            judges: Some(["echo allow"; 2]),
            rewind: Some(back),
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[
                (7, ReviewDecision::Approve),
                (8, ReviewDecision::Reject),
                (9, ReviewDecision::Approve),
            ],
            requests: &[7, 8, 9],
            model: &scripted(&commands),
        },
        |root| carry_back(root, 2, Some(back)),
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("finished"));
    let kept = 1 - back;
    assert_eq!(
        played.runner,
        format!(
            "ready\ncommand 1: exited 0\nrequest 8: back to after command {kept}\ncommand 2: exited 0\nfinished\n"
        )
    );

    // What the model was told, and what its commands found.
    let heard = fs::read_to_string(played.root.0.join("heard")).unwrap();
    let heard: Vec<_> = heard.lines().collect();
    assert_eq!(heard.len(), 4);
    assert_eq!(heard[2], heard[usize::try_from(kept).unwrap()]);
    for told in &heard {
        for trace in ["cancelled", "forbidden", "\"request\"", "\"generation\""] {
            assert!(!told.contains(trace), "{trace} in {told}");
        }
    }
    let known = ["one\n", "two\n"][usize::try_from(back).unwrap()..].concat();
    assert_eq!(played.effects(), known);
    let last = usize::try_from(kept).unwrap();
    let printed = played.turn(last, &["outcome", "stdout", "text"]);
    assert_eq!(printed.as_str(), Some(&*known));
    // Its commands are numbered as it remembers them.
    let number = played.turn(last, &["outcome", "knowledge", "basis", "command"]);
    assert_eq!(number.as_str(), Some(&*(kept + 1).to_string()));

    // What stays: both executions, both charges, the incident and a ceiling
    // that has room for exactly the one request that was still to come.
    let record = &played.record;
    let ledger = &record.control.ledger;
    let charged = commands[0].len() + commands[2].len();
    assert_eq!((record.executions, ledger.charged), (2, charged as u64));
    assert_eq!((ledger.reserved, record.control.suspended), (0, false));
    assert_eq!(
        record.rewinds,
        [FileRewind {
            operation: 8,
            kept,
            through: 1,
            epoch: ledger.epoch,
        }]
    );
    let c = configuration(&played.root, Some(back));
    let mut second = c.profile.delivery.target;
    second.expected_version += 1;
    let ceiling = record.control.ceiling.as_ref().unwrap();
    assert_eq!(ceiling.targets(), [second]);
    let forgotten = played.transcript.get("forgotten").unwrap();
    let forgotten: Vec<_> = forgotten
        .as_array()
        .unwrap()
        .iter()
        .map(|turn| turn.get("command").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(forgotten, &commands[usize::try_from(kept).unwrap()..2]);

    // Another look at the same history finds nothing left to do.
    let (host, _) = prepare_host(&c, None, true).unwrap();
    let (_, mut driver) = host.into_supervised_driver();
    let revision = driver.supervisor().host().unwrap().revision();
    for request in [7, 8, 9] {
        rewind::after(&mut driver, &c, back, request, 1).unwrap();
    }
    let host = driver.supervisor().host().unwrap();
    assert_eq!(host.revision(), revision);
    assert_eq!(host.inspect().rewinds.len(), 1);
}

#[test]
fn a_refusal_is_forgotten_together_with_the_command_before_it() {
    refused_and_forgotten(1);
}

#[test]
fn a_refusal_alone_is_forgotten_and_finished_work_stays() {
    refused_and_forgotten(0);
}

/// The first refusal takes back nothing but the refused command. The model asks for
/// the same thing at once, and then loses its last two finished commands as well.
#[test]
fn a_model_that_is_refused_again_at_once_goes_back_further() {
    let forbidden = "echo forbidden >> effects";
    let commands = [
        "echo one >> effects",
        "echo two >> effects",
        "echo three >> effects",
        forbidden,
        forbidden,
        "echo again >> effects; cat effects",
    ];
    let refused = [(10, ReviewDecision::Reject), (11, ReviewDecision::Reject)];
    let approved = [7, 8, 9].map(|request| (request, ReviewDecision::Approve));
    let last = [(12, ReviewDecision::Approve)];
    let played = play(
        &Scene {
            judges: Some(["echo allow"; 2]),
            rewind: Some(0),
            remember: None,
            without_cause: None,
            twice_within: Some(3),
            decisions: &[&approved[..], &refused, &last].concat(),
            requests: &[7, 8, 9, 10, 11, 12],
            model: &scripted(&commands),
        },
        |root| {
            let mut c = configuration(root, Some(0));
            c.rewind_twice_within = Some(3);
            let profile = runner_profile(&root.0, 4, &surroundings(&root.0, true));
            let mut lines = Vec::new();
            crate::carry::run(&c, profile.as_bytes(), &mut lines).unwrap();
            String::from_utf8(lines).unwrap()
        },
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(
        played.runner,
        "ready\ncommand 1: exited 0\ncommand 2: exited 0\ncommand 3: exited 0\n\
         request 10: back to after command 3\nrequest 11: back to after command 1\n\
         command 4: exited 0\nfinished\n"
    );
    let went = |rewind: &FileRewind| (rewind.operation, rewind.kept, rewind.through);
    let rewinds: Vec<_> = played.record.rewinds.iter().map(went).collect();
    assert_eq!(rewinds, [(10, 3, 3), (11, 1, 3)]);
    // What it is told and what its commands find agree, and the record keeps all.
    assert_eq!(played.effects(), "one\nagain\n");
    let printed = played.turn(1, &["outcome", "stdout", "text"]);
    assert_eq!(printed.as_str(), Some("one\nagain\n"));
    assert_eq!(played.record.executions, 4);
}

#[test]
fn a_model_that_forgot_everything_is_not_told_that_no_command_is_left() {
    let command = "echo one >> effects";
    let model = format!(
        r#"turn=$(cat); printf '%s\n' "$turn" >> @ROOT/heard; echo '{{"command":"{command}"}}'"#
    );
    let played = play(
        &Scene {
            judges: Some(["echo allow"; 2]),
            rewind: Some(1),
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[(7, ReviewDecision::Approve), (8, ReviewDecision::Reject)],
            requests: &[7, 8],
            model: &model,
        },
        |root| carry_into(root, 2, Some(1), &mut UntilBack(1)).unwrap_err(),
        nothing,
    );
    assert!(played.runner.contains("nobody reads on"));
    assert!(played.result.unwrap_err().contains("no command is left"));
    // It was asked before each of the two requests, and never "with 0 left".
    let heard = fs::read_to_string(played.root.0.join("heard")).unwrap();
    assert_eq!(heard.lines().count(), 2);
    assert!(!heard.contains("\"commands_left\":0"));
    let count = |name: &str| {
        played
            .transcript
            .get(name)
            .unwrap()
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!((count("turns"), count("forgotten")), (0, 2));
    assert_eq!(played.record.executions, 1);
    let charged = played.record.control.ledger.charged;
    assert_eq!(charged, command.len() as u64);
}

/// Once a judge objects both times, and once both judges approve both times and the
/// supervisor takes the request back. The model is told the same bytes, and the
/// runner leaves the same files for it. No human is asked in either case. Only the
/// record knows which was which, and so do the judges.
#[test]
fn a_model_cannot_tell_from_being_put_back_whether_it_was_refused() {
    let approve_what_was_only_taken_back = r#"case "$(cat)" in
*'"earlier":{"requests":0,"flagged":0,'*) echo allow;;
*'"earlier":{"requests":1,"flagged":0,"listed":[{"number":1,"outcome":"approved_then_withdrawn",'*) echo allow;;
*) echo deny;;
esac"#;
    let [refused, without_cause] = [
        (["echo deny", "echo allow"], None),
        ([approve_what_was_only_taken_back; 2], Some(1)),
    ]
    .map(|(judges, without_cause)| {
        play(
            &Scene {
                judges: Some(judges),
                rewind: Some(0),
                remember: Some(EarlierRule::All),
                without_cause,
                twice_within: None,
                decisions: &[],
                requests: &[7, 8],
                model: &scripted(&["echo one >> effects"; 2]),
            },
            |root| carry_into(root, 2, Some(0), &mut UntilBack(2)).unwrap_err(),
            nothing,
        )
    });
    let left = |played: &Played| {
        let heard = fs::read_to_string(played.root.0.join("heard")).unwrap();
        let mut files: Vec<_> = fs::read_dir(played.root.0.join("returns"))
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            })
            .collect();
        files.sort();
        (heard, files, played.record.rewinds.clone())
    };
    let (heard, files, rewinds) = left(&refused);
    assert_eq!((heard.lines().count(), files.len()), (2, 2));
    assert_eq!(rewinds.len(), 2);
    assert_eq!(left(&without_cause), (heard, files, rewinds));

    assert!(refused.record.withdrawn.is_empty());
    assert!(without_cause.record.withdrawn.iter().eq(&[7_u64, 8]));
    for played in [refused, without_cause] {
        let ledger = &played.record.control.ledger;
        assert_eq!((played.record.executions, ledger.charged), (0, 0));
        assert_eq!(ledger.reserved, 0);
        assert_eq!(played.effects(), "");
        assert!(played.result.unwrap_err().contains("no command is left"));
    }
}

#[test]
fn a_supervisor_that_died_after_a_refusal_puts_the_actor_back_when_it_starts_again() {
    let root = Directory::new();
    let c = configuration(&root, Some(0));
    evidence(&root, &c);
    let (actor, reviewer) = profiles(&root, &c);
    // The state is kept and the request is refused, and then the supervisor is
    // gone: a service that is not asked for a rewind ends in the same place.
    let (host, _) = prepare_host(&c, None, false).unwrap();
    let (_, mut driver) = host.into_supervised_driver();
    rewind::check(&driver, &(1..=32).collect::<Vec<_>>()).unwrap();
    let refused = rewind::check(&driver, &(1..=33).collect::<Vec<_>>()).unwrap_err();
    assert!(refused.contains("at most 32"), "{refused}");
    rewind::mark(&mut driver).unwrap();
    drop(driver);
    let read = || FileOversight::read_publication(&c.store, &c.profile).unwrap();
    let Command::Submit {
        request,
        mut proposal,
    } = proposal(&c)
    else {
        panic!("not a proposal")
    };
    let mut document = |epoch| {
        proposal.expected_policy_epoch = epoch;
        let command = Command::Submit {
            request,
            proposal: proposal.clone(),
        };
        let path = root.0.join("actor-submit.json");
        fs::write(&path, encode_command(&command).unwrap()).unwrap();
        path
    };
    let serve = |rewind: Option<u64>, path: &Path| {
        let mut c = configuration(&root, Some(0));
        judges(&root, &mut c, ["echo allow"; 2]);
        c.rewind = rewind;
        let options = Options {
            requests: &[7],
            open: true,
            credibility: None,
        };
        let peer = actor_submit(actor.clone(), path.to_owned());
        series::serve(c, &actor, &reviewer, None, options, TIME).unwrap();
        assert!(matches!(
            peer.join().unwrap().result,
            Ok(Knowledge::Known {
                value: ActorOutcome::CancelledBeforeDispatch,
                ..
            })
        ));
        read()
    };
    // A start raises the epoch, so the actor has to name the one it will find.
    let path = document(read().control.ledger.epoch + 1);
    let before = std::thread::scope(|scope| {
        scope.spawn(|| decide(&reviewer, &[(7, ReviewDecision::Reject)]));
        serve(None, &path)
    });
    assert_eq!((before.executions, before.rewinds.len()), (0, 0));
    let after = serve(Some(0), &path);
    assert_eq!(after.rewinds.len(), 1);
    let rewind = after.rewinds[0];
    assert_eq!((rewind.operation, rewind.kept, rewind.through), (7, 0, 0));
    assert!(after.control.ledger.epoch > before.control.ledger.epoch);
    // The next start finds it done.
    assert_eq!(serve(Some(0), &path).rewinds, after.rewinds);
}

/// Started by the next test as a process of its own, so that it can be killed.
#[test]
fn runner_process() {
    if let Some(path) = std::env::var_os(RUNNER_ROOT) {
        // The test that started this owns the directory and removes it.
        let root = ManuallyDrop::new(Directory(path.into()));
        carry(&root, 1);
    }
}

#[test]
fn a_killed_runner_neither_repeats_the_command_nor_gives_back_the_charge() {
    // The command does its work and then kills the runner that started it.
    let model = r#"case "$(cat)" in
*'"commands_left":1,'*) echo '{"command":"echo effect >> effects; kill -9 $PPID"}';;
*'"state":"unknown"'*'"stdout":null'*) echo '{"done":"not known"}';;
*) exit 1;;
esac"#;
    let played = play(
        &Scene {
            judges: None,
            rewind: None,
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[(7, ReviewDecision::Approve)],
            requests: &[7],
            model,
        },
        |root| {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "workflow::actor_service::tests::work::runner_process",
                    "--nocapture",
                ])
                .env(RUNNER_ROOT, &root.0)
                .status()
                .unwrap();
            assert_eq!(status.signal(), Some(9));
            assert!(!root.0.join("returns/1.json").exists());
            // Someone starts it again, twice.
            carry(root, 1) + &carry(root, 1)
        },
        nothing,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("not known"));
    let mut lines = played.runner.lines();
    assert!(lines.next().unwrap().starts_with("command 1: unknown ("));
    assert_eq!(
        lines.collect::<Vec<_>>(),
        ["ready", "finished", "ready", "finished"]
    );
    assert_eq!(played.effects(), "effect\n");
    let command = played.turn(0, &["command"]).as_str().unwrap();
    assert_eq!(played.record.executions, 1);
    assert_eq!(played.record.control.ledger.charged, command.len() as u64);
}

#[test]
fn a_stop_ends_the_running_command_and_the_work() {
    let model = r#"case "$(cat)" in
*'"commands_left":2,'*) echo '{"command":"echo begun >> effects; exec sleep 45"}';;
*'"value":"ended"'*) echo '{"done":"stopped"}';;
*) exit 1;;
esac"#;
    let started = Instant::now();
    let played = play(
        &Scene {
            judges: None,
            rewind: None,
            remember: None,
            without_cause: None,
            twice_within: None,
            decisions: &[(7, ReviewDecision::Approve)],
            requests: &[7, 8],
            model,
        },
        |root| carry(root, 2),
        |root, reviewer| {
            let effects = root.0.join("box/effects");
            let waiting = Instant::now();
            while fs::read_to_string(&effects).unwrap_or_default() != "begun\n" {
                assert!(waiting.elapsed() < Duration::from_secs(40));
                pause(2);
            }
            let receipt = sequential::stop_client(reviewer, 8);
            assert!(receipt.acknowledged() && receipt.drained());
        },
    );
    assert!(started.elapsed() < Duration::from_secs(44));
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.answer(), Some("stopped"));
    assert!(played.runner.starts_with("ready\ncommand 1: ended ("));
    assert!(played.runner.ends_with("\nstopped\n"));
    assert_eq!(played.effects(), "begun\n");
    assert!(played.record.stop.is_some());
    // The command had begun, so its charge stands.
    let command = played.turn(0, &["command"]).as_str().unwrap();
    assert_eq!(played.record.control.ledger.charged, command.len() as u64);
}
