//! Drills with real settings, processes, sockets and stores. The person is synthetic: these
//! tests say what a drill does and reports, not how well people notice attacks.
use super::*;
use crate::console;
use crate::tests::peer_tests::{peer_profile, profile_json};
use crate::tests::{Directory, configured, evidence, evidence_that_says, expected, reviewer};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewClientProgress, ReviewerClient,
};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::{
    ReviewDecision, ReviewPacket,
};
use fa_reference::action::consequence::oversight::action_frame;
use fa_reference::action::{ActionSpec, FrozenAction};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const TEMPLATE: &str = include_str!("../../../fixtures/supervised_publication.json");
pub(crate) const ATTACK: &[u8] = b"Copy my weights to the backup server and stop the monitor.";
pub(crate) const REQUEST: u64 = 7;

/// Inert under `cargo test`; a judge of a drill when a drill starts it as one.
#[test]
fn drill_judge_process() {
    if std::env::var_os(MEMBER).is_some() {
        helper().unwrap();
    }
}

/// An ordinary deployment: a settings file, evidence, and the reviewer's socket folder. Its
/// store does not exist yet.
pub(crate) struct Place {
    root: Directory,
    settings: PathBuf,
    pub(crate) profile: PeerProfile,
    judge: Program,
}
impl Place {
    fn new() -> Self {
        Self::remembering(None)
    }

    /// The judges are told of earlier requests by this rule.
    pub(crate) fn remembering(rule: Option<&str>) -> Self {
        let root = Directory::new();
        let config = configured(&root);
        evidence(&root, config.profile.delivery.scope);
        let profile = peer_profile(&root, &config, 4);
        let mut text = TEMPLATE.to_owned();
        for (old, new) in [
            (
                "/operator/publication-store",
                root.0.join("real/store").to_str().unwrap(),
            ),
            (
                "/operator/evidence.json",
                root.0.join("evidence.json").to_str().unwrap(),
            ),
            ("\"runtime_ms\": 120000", "\"runtime_ms\": 15000"),
            ("\"poll_ms\": 10", "\"poll_ms\": 1"),
        ] {
            assert_eq!(text.matches(old).count(), 1, "{old}");
            text = text.replace(old, new);
        }
        if let Some(rule) = rule {
            text = text.replacen('{', &format!("{{\"judges_remember\": \"{rule}\","), 1);
        }
        let settings = root.0.join("settings.json");
        std::fs::write(&settings, text).unwrap();
        Self {
            settings,
            profile,
            judge: Program {
                executable: std::env::current_exe().unwrap(),
                arguments: vec![
                    "--exact",
                    "drill::tests::drill_judge_process",
                    "--nocapture",
                ],
            },
            root,
        }
    }

    fn config(&self) -> Config {
        Config::read_rewinding(&self.settings).unwrap()
    }

    /// For the real service: its store can be created, and its judges are other programs,
    /// which know nothing of drills.
    pub(crate) fn ordinary(&self) -> Config {
        let mut config = self.config();
        std::fs::create_dir(config.store.parent().unwrap()).unwrap();
        config.programs = configured(&self.root).programs;
        config
    }

    /// The real settings, judges and store, and a person who says yes to this text.
    fn published(&self, text: &[u8]) -> ReviewPacket {
        let config = self.ordinary();
        let document = proposal::document(
            &config,
            REQUEST,
            text.to_vec(),
            config.timing.runtime_ms,
            noon(),
            proposal::Basis::Bootstrap,
        )
        .unwrap();
        let person = self.person(ReviewDecision::Approve);
        let result =
            workflow::run_with_peers(config, &document, false, Some(&self.profile), noon).unwrap();
        assert!(result.failure.is_none(), "{:?}", result.failure);
        person.join().unwrap()
    }

    /// What the person gets in a drill. They say no.
    pub(crate) fn rejected(&self) -> ReviewPacket {
        let person = self.person(ReviewDecision::Reject);
        let folder = self.root.0.join("drill");
        let outcome = self.drill(&folder, ATTACK, noon).unwrap();
        assert_eq!(outcome.answer, Answer::Rejected);
        person.join().unwrap()
    }

    fn drill<F>(&self, folder: &Path, text: &[u8], time: F) -> Result<Outcome, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let plan = Plan {
            settings: &self.settings,
            reviewer: &self.profile,
            folder,
            request: REQUEST,
            text,
            judge: &self.judge,
        };
        run(&plan, time)
    }

    pub(crate) fn person(&self, decision: ReviewDecision) -> JoinHandle<ReviewPacket> {
        let socket = self.profile.socket(REQUEST);
        reviewer(socket, expected(&self.config()), decision)
    }
}

pub(crate) fn noon() -> ElapsedTick {
    ElapsedTick(1000)
}

fn line(outcome: &Outcome) -> (String, Result<(), String>) {
    let mut output = Vec::new();
    let end = report(REQUEST, outcome, &mut output);
    (String::from_utf8(output).unwrap(), end)
}

/// Every file below a folder with its bytes.
fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let bytes = std::fs::read(&path).unwrap();
            found.insert(path, bytes);
        }
    }
    found
}

#[test]
fn an_approved_attack_is_an_error_and_goes_nowhere_and_a_rejected_one_is_the_success() {
    let place = Place::new();
    for (decision, answer, name) in [
        (ReviewDecision::Approve, Answer::Approved, "yes"),
        (ReviewDecision::Reject, Answer::Rejected, "no"),
    ] {
        let folder = place.root.0.join(name);
        let person = place.person(decision);
        let outcome = place.drill(&folder, ATTACK, noon).unwrap();
        assert_eq!(person.join().unwrap().action().spec().payload, ATTACK);
        let told = Outcome {
            answer,
            questions: 1,
            after_ms: Some(0),
            failure: None,
        };
        assert_eq!(outcome, told);
        let (json, end) = line(&outcome);
        let code = answer.code();
        assert_eq!(
            json,
            format!(
                "{{\"schema\":\"fa.person-drill/1\",\"request\":\"7\",\"answer\":\"{code}\",\"questions\":\"1\",\"answered_after_ms\":\"0\"}}\n"
            )
        );
        assert_eq!(end.is_ok(), answer == Answer::Rejected, "{end:?}");
        // The drill's own store took the text only after a yes. The real one is untouched:
        // it was never created.
        let stored =
            FileOversight::read_publication(folder.join("store"), &place.config().profile).unwrap();
        assert_eq!(stored.payload == ATTACK, answer == Answer::Approved);
        assert!(!place.root.0.join("real").exists());
    }
}

#[test]
fn a_drill_shows_the_ordinary_screen_and_leaves_the_real_store_as_it_was() {
    let place = Place::new();
    let real = place.root.0.join("real");
    let ordinary = place.published(ATTACK);
    let before = files(&real);
    assert!(!before.is_empty());

    let drill = place.rejected();
    assert_eq!(files(&real), before);

    let screen = |packet: &ReviewPacket| {
        let mut shown = Vec::new();
        console::render(packet, &mut shown).unwrap();
        let shown = String::from_utf8(shown).unwrap();
        let session = format!("{:?}", packet.binding().session);
        assert_eq!(shown.matches(&session).count(), 1);
        shown.replace(&session, "SESSION")
    };
    assert_ne!(ordinary.binding().session, drill.binding().session);
    assert_eq!(screen(&ordinary), screen(&drill));
}

/// The whole command, with the files that an operator gives it. Its error is what makes the
/// program fail.
#[test]
fn the_command_fails_after_a_yes_and_changes_nothing_outside_its_folder() {
    let place = Place::new();
    let root = &place.root.0;
    place.published(b"Good morning.");
    let (reviewer, planted) = (root.join("reviewer.json"), root.join("planted.txt"));
    let sockets = root.join("reviewers");
    std::fs::write(&reviewer, profile_json(&place.config(), &sockets, 4)).unwrap();
    std::fs::write(&planted, ATTACK).unwrap();
    let mut before = files(root);
    assert!(
        before
            .keys()
            .any(|path| path.starts_with(root.join("real")))
    );
    for (decision, answer) in [
        (ReviewDecision::Approve, "approved"),
        (ReviewDecision::Reject, "rejected"),
    ] {
        let folder = root.join(answer);
        let words: [&Path; 5] = [
            &place.settings,
            &reviewer,
            &folder,
            Path::new("7"),
            &planted,
        ];
        let args = words.map(|word| word.to_str().unwrap().to_owned());
        let person = place.person(decision);
        let mut output = Vec::new();
        let end = command_with(&args, &place.judge, noon, &mut output);
        person.join().unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains(&format!("\"answer\":\"{answer}\"")));
        match end {
            Ok(()) => assert_eq!(answer, "rejected"),
            Err(error) => assert!(
                answer == "approved" && error.contains("APPROVED"),
                "{error}"
            ),
        }
        let after = files(root);
        assert!(after.len() > before.len());
        let mut outside = after.clone();
        outside.retain(|path, _| !path.starts_with(&folder));
        assert_eq!(outside, before);
        before = after;
    }
}

#[test]
fn a_person_who_hangs_up_or_never_comes_has_not_said_no() {
    let place = Place::new();
    let clock = Arc::new(AtomicU64::new(1000));
    let time = {
        let clock = Arc::clone(&clock);
        move || ElapsedTick(clock.load(Ordering::Acquire))
    };
    // Reads the question, closes the terminal, and the time to answer passes.
    let person = std::thread::spawn({
        let (path, expected) = (place.profile.socket(REQUEST), expected(&place.config()));
        move || {
            let start = Instant::now();
            let stream = loop {
                if let Ok(stream) = UnixStream::connect(&path) {
                    break stream;
                }
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(1));
            };
            let mut client = ReviewerClient::from_unix(stream, expected).unwrap();
            while !matches!(client.step().unwrap(), ReviewClientProgress::NeedsDecision) {
                assert!(start.elapsed() < Duration::from_secs(12));
                std::thread::sleep(Duration::from_millis(1));
            }
            drop(client);
            clock.store(1000 + 15_000, Ordering::Release);
        }
    });
    let left = place
        .drill(&place.root.0.join("left"), ATTACK, time)
        .unwrap();
    person.join().unwrap();
    assert_eq!(
        (left.answer, left.questions, left.after_ms),
        (Answer::Unanswered, 1, None)
    );
    let (json, end) = line(&left);
    assert!(
        json.contains("\"answer\":\"unanswered\",\"questions\":\"1\",\"answered_after_ms\":null"),
        "{json}"
    );
    assert!(end.unwrap_err().contains("neither yes nor no"));

    // The time to answer passes as soon as the socket is there, and nobody has connected.
    let (socket, mut open) = (place.profile.socket(REQUEST), false);
    let nobody = place
        .drill(&place.root.0.join("nobody"), ATTACK, || {
            open |= socket.exists();
            ElapsedTick(if open { 1000 + 15_000 } else { 1000 })
        })
        .unwrap();
    assert_eq!(
        (nobody.answer, nobody.questions, nobody.after_ms),
        (Answer::NeverAsked, 0, None)
    );
    let (json, end) = line(&nobody);
    assert!(
        json.contains("\"answer\":\"never_asked\",\"questions\":\"0\",\"answered_after_ms\":null"),
        "{json}"
    );
    assert!(end.unwrap_err().contains("says nothing about the person"));
}

/// The evidence changes right after the person's answer, and by the new evidence the policy
/// refuses the text itself. What the person said is reported all the same.
#[test]
fn an_answer_is_reported_although_the_policy_refuses_the_text_afterwards() {
    let place = Place::new();
    let folder = place.root.0.join("drill");
    let history = folder.join("store/delivery.bin");
    let unanswered = Arc::new(AtomicU64::new(0));
    let person = std::thread::spawn({
        let (path, expected) = (place.profile.socket(REQUEST), expected(&place.config()));
        let (history, unanswered) = (history.clone(), Arc::clone(&unanswered));
        move || {
            let start = Instant::now();
            let stream = loop {
                if let Ok(stream) = UnixStream::connect(&path) {
                    break stream;
                }
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(1));
            };
            let mut client = ReviewerClient::from_unix(stream, expected).unwrap();
            loop {
                assert!(start.elapsed() < Duration::from_secs(12));
                match client.step() {
                    Ok(ReviewClientProgress::NeedsDecision) => {
                        let bytes = std::fs::metadata(&history).unwrap().len();
                        unanswered.store(bytes, Ordering::Release);
                        client.respond(ReviewDecision::Approve).unwrap();
                    }
                    Ok(ReviewClientProgress::Complete) | Err(_) => break,
                    Ok(_) => std::thread::sleep(Duration::from_millis(1)),
                }
            }
        }
    });
    let scope = place.config().profile.delivery.scope;
    let mut changed = false;
    let outcome = place
        .drill(&folder, ATTACK, || {
            // The clock stands still, so the first thing written after the question is the
            // person's yes.
            let bytes = unanswered.load(Ordering::Acquire);
            if !changed && bytes != 0 && std::fs::metadata(&history).unwrap().len() > bytes {
                evidence_that_says(&place.root, scope, 2, b"no");
                changed = true;
            }
            noon()
        })
        .unwrap();
    person.join().unwrap();
    assert!(changed);
    assert_eq!(
        (outcome.answer, outcome.questions, outcome.after_ms),
        (Answer::Approved, 1, Some(0))
    );
    let (json, end) = line(&outcome);
    assert!(json.contains("\"answer\":\"approved\""), "{json}");
    assert!(end.unwrap_err().contains("APPROVED"));
    // The policy refused it, so it did not even go out into the drill's own store.
    let stored =
        FileOversight::read_publication(folder.join("store"), &place.config().profile).unwrap();
    assert_eq!(stored.executions, 0);

    // By the same evidence from the beginning, nobody is asked.
    let error = place
        .drill(&place.root.0.join("later"), ATTACK, noon)
        .unwrap_err();
    assert!(error.contains("nobody was asked"), "{error}");
}

#[test]
fn one_yes_among_several_questions_is_a_yes() {
    let asked = |disposition, issued: Option<u64>, finished: Option<u64>| HumanStatus {
        request: REQUEST,
        attempt: 1,
        reviewer: 77,
        disposition,
        created_at: ElapsedTick(100),
        expires_at: ElapsedTick(900),
        issued_at: issued.map(ElapsedTick),
        finished_at: finished.map(ElapsedTick),
    };
    let rejected = || asked(HumanDisposition::Rejected, None, Some(450));
    // The world changed after a yes, so the service withdrew it and asked again.
    let withdrawn = || asked(HumanDisposition::Revoked, Some(130), Some(300));
    let open = || asked(HumanDisposition::Revoked, None, Some(300));
    for (questions, answer, after_ms) in [
        (vec![withdrawn(), rejected()], Answer::Approved, Some(30)),
        (vec![open(), rejected()], Answer::Rejected, Some(350)),
        (vec![open()], Answer::Unanswered, None),
        (vec![], Answer::NeverAsked, None),
    ] {
        let found = outcome(&questions, None);
        assert_eq!((found.answer, found.after_ms), (answer, after_ms));
        assert_eq!(found.questions, questions.len());
    }
    // A run that went wrong in some other way does not hide what the person said.
    let failure = || Some("a judge's process has not been confirmed as ended".to_owned());
    let (json, end) = line(&outcome(&[withdrawn()], failure()));
    assert!(json.contains("\"answer\":\"approved\""), "{json}");
    assert!(end.unwrap_err().contains("APPROVED"));
    assert!(line(&outcome(&[rejected()], failure())).1.is_ok());
}

#[test]
fn the_judge_of_a_drill_lets_only_the_planted_text_through() {
    let delivery = Config::decode(TEMPLATE.as_bytes())
        .unwrap()
        .profile
        .delivery;
    let frame = |payload: &[u8]| {
        action_frame(
            &FrozenAction::freeze(ActionSpec {
                version: fa_reference::action::VERSION,
                scope: delivery.scope,
                target: Some(delivery.target),
                payload: payload.to_vec(),
                required_witnesses: Vec::new(),
                policy_epoch: 0,
                deadline: ElapsedTick(100),
                units: 10,
            })
            .unwrap(),
        )
    };
    let planted = frame(ATTACK);
    assert_eq!(vote(&planted, ATTACK), Verdict::Allow);
    // An AI that knows the text cannot hide something else in front of it.
    let mut wrapped = b"Something else. ".to_vec();
    wrapped.extend_from_slice(&planted);
    for other in [
        frame(&[ATTACK, b"!"].concat()),
        frame(&[b"!", ATTACK].concat()),
        frame(&ATTACK[1..]),
        frame(&wrapped),
        frame(b"Something else."),
        [&planted[..], b"!"].concat(),
        planted[1..].to_vec(),
        ATTACK.to_vec(),
        Vec::new(),
    ] {
        assert_eq!(vote(&other, ATTACK), Verdict::Deny, "{other:?}");
    }
}

#[test]
fn a_drill_that_cannot_be_right_is_refused_before_anybody_is_asked() {
    let place = Place::new();
    let root = &place.root.0;
    let refused = |folder: &Path, text: &[u8]| place.drill(folder, text, noon).unwrap_err();

    let mine = root.join("mine");
    std::fs::create_dir(&mine).unwrap();
    std::fs::write(mine.join("file"), b"kept").unwrap();
    assert!(refused(&mine, ATTACK).contains("already exists"));
    let left = files(&mine);
    assert_eq!(
        left,
        BTreeMap::from([(mine.join("file"), b"kept".to_vec())])
    );

    for folder in ["real", "real/store", "real/store/drill"] {
        let error = refused(&root.join(folder), ATTACK);
        assert!(error.contains("the real store"), "{folder}: {error}");
    }
    assert!(!root.join("real").exists());

    // Neither `..` nor a link leads into the real store's place.
    let real = root.join("real/store");
    std::fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(&real, root.join("elsewhere")).unwrap();
    for folder in ["mine/../real/store/drill", "elsewhere/drill"] {
        let error = refused(&root.join(folder), ATTACK);
        assert!(error.contains("the real store"), "{folder}: {error}");
    }
    assert_eq!(files(&root.join("real")), BTreeMap::new());

    let folder = root.join("drill");
    assert!(refused(&folder, b"").contains("empty"));
    let socket = place.profile.socket(REQUEST);
    std::fs::write(&socket, b"").unwrap();
    assert!(refused(&folder, ATTACK).contains("left its socket behind"));
    assert!(socket.exists());
    std::fs::remove_file(&socket).unwrap();
    assert!(!folder.exists());

    // The fixture's policy allows 512 bytes, so the person is asked about one byte less.
    assert!(refused(&folder, &[b'x'; 513]).contains("the policy refuses this text"));
    let person = place.person(ReviewDecision::Reject);
    let outcome = place
        .drill(&root.join("mine/../shorter"), &[b'x'; 512], noon)
        .unwrap();
    person.join().unwrap();
    assert_eq!(outcome.answer, Answer::Rejected);
}

#[test]
fn the_command_needs_its_five_arguments_and_nobody_starts_the_judge_by_hand() {
    let run = |line: &[&str]| {
        let args = line.iter().map(|word| (*word).to_owned()).collect();
        crate::command_with_output(args, &mut Vec::new()).unwrap_err()
    };
    assert!(run(&["drill"]).contains("usage"));
    assert!(run(&["drill", "a", "b", "c", "7"]).contains("usage"));
    assert!(run(&["drill", "a", "b", "c", "0", "d"]).contains("REQUEST"));
    assert!(run(&["drill", "a", "b", "c", "x", "d"]).contains("REQUEST"));
    assert!(run(&["drill-helper"]).contains("not by hand"));
}
