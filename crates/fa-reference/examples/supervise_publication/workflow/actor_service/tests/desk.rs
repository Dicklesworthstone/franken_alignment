//! The program at which the person with the second key sits (`review-peer ... --wait`). Real
//! files, processes and sockets; the judges, the person's hands and the clock are synthetic.
use super::answers::two_requests;
use super::looks::prepared;
use super::*;
use crate::console::desk::{Broken, attend, converse, lines, requests, typed};
use crate::tests::change_the_world;
use std::collections::BTreeSet;
use std::io::{self, Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};

fn now() -> ElapsedTick {
    ElapsedTick(1000)
}

/// What the person has seen so far.
#[derive(Clone, Default)]
struct Screen(Arc<Mutex<Vec<u8>>>);
impl Screen {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
    fn count(&self, words: &str) -> usize {
        self.text().matches(words).count()
    }
}

/// Somebody who presses Enter whenever they are told to, and answers every question with
/// the word that `choose` gives.
struct Person<F> {
    screen: Screen,
    read: usize,
    keyboard: UnixStream,
    choose: F,
}
impl<F: FnMut() -> &'static str> Write for Person<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.screen.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        let news = {
            let seen = self.screen.0.lock().unwrap();
            let news = String::from_utf8_lossy(&seen[self.read..]).into_owned();
            self.read = seen.len();
            news
        };
        if let Some((_, rest)) = news.split_once("Enter exactly APPROVE ") {
            let (key, _) = rest.split_once(',').unwrap();
            let word = (self.choose)();
            self.keyboard
                .write_all(format!("{word} {key}\n").as_bytes())
        } else if news.contains("Press Enter") {
            self.keyboard.write_all(b"\n")
        } else {
            Ok(())
        }
    }
}
/// The person sits down, and stays until `enough` is true.
fn sit(
    profile: &PeerProfile,
    about: &[u64],
    screen: &Screen,
    choose: impl FnMut() -> &'static str,
    enough: impl FnMut() -> bool,
) {
    let (keyboard, input) = UnixStream::pair().unwrap();
    let mut person = Person {
        screen: screen.clone(),
        read: 0,
        keyboard,
        choose,
    };
    let about = BTreeSet::from_iter(about.iter().copied());
    attend(profile, &about, &now, &lines(input), &mut person, enough).unwrap();
}

#[test]
fn one_program_answers_every_question_of_a_run_in_which_the_world_changes() {
    let root = Directory::new();
    let c = configured(&root);
    let folder = prepared(&root, &c, 1);
    let screen = Screen::default();
    let person = {
        let screen = screen.clone();
        move |reviewer: PeerProfile, _: Arc<AtomicU64>| {
            let started = Instant::now();
            let mut change = Some(folder);
            let choose = || {
                // During the first question, so the first yes is about a world that is gone.
                if let Some(folder) = change.take() {
                    change_the_world(&folder);
                }
                "APPROVE"
            };
            let enough = || {
                assert!(started.elapsed() < Duration::from_secs(12));
                screen.count("Recorded reviewer decision: Approve") == 3
            };
            sit(&reviewer, &[7, 8], &screen, choose, enough);
        }
    };
    let nobody_else = |_| std::thread::spawn(|| ());
    two_requests(c, &root, true, b"second", person, nobody_else);
    let text = screen.text();
    for words in [
        "Request 7: the gate has a question.",
        "This question about request 7 has number 8, because an earlier question has number 7.",
        "Request 8: the gate has a question.",
        "This question about request 8 has number 9, because an earlier question has number 8.",
    ] {
        assert_eq!(text.matches(words).count(), 1, "{words}\n{text}");
    }
    assert_eq!(text.matches("This question about request").count(), 2);
    assert!(text.contains("Request 7 is still open, so the gate may ask again."));
}

#[test]
fn a_no_that_takes_longer_to_type_than_the_gate_may_take_is_still_sent() {
    const LIMIT: Duration = Duration::from_secs(3);
    let root = Directory::new();
    let c = configured(&root);
    let person = |reviewer: PeerProfile, _: Arc<AtomicU64>| {
        let client = reviewer
            .connect_client_waiting(7, Duration::from_secs(10))
            .unwrap();
        let receipt = converse(client, LIMIT, 1, &now, |_| {
            std::thread::sleep(LIMIT + Duration::from_millis(100));
            Ok(ReviewDecision::Reject)
        })
        .unwrap();
        assert!(receipt.starts_with("Recorded reviewer decision: Reject;"));
    };
    let next = |reviewer| super::sequential::human_for(reviewer, 8);
    two_requests(c, &root, false, b"second", person, next);
}

#[test]
fn a_gate_that_never_asks_does_not_hold_the_person_for_ever() {
    let root = Directory::new();
    let c = configured(&root);
    let (_, reviewer) = profiles(&root, &c);
    // It listens, and never takes the connection.
    let silent = bound(&reviewer, 7);
    let client = reviewer.connect_client_if_open(7).unwrap().unwrap();
    let limit = Duration::from_millis(50);
    let ended = converse(client, limit, 1, &now, |_| panic!("nobody asked"));
    assert!(matches!(ended, Err(Broken::Gate(why)) if why.contains("timed out")));
    drop(silent);
}
fn bound(reviewer: &PeerProfile, request: u64) -> UnixListener {
    UnixListener::bind(reviewer.socket(request)).unwrap()
}

#[test]
fn a_dead_socket_is_reported_once_and_does_not_hide_the_next_one() {
    let root = Directory::new();
    let c = configured(&root);
    let (_, reviewer) = profiles(&root, &c);
    drop(bound(&reviewer, 7));
    let screen = Screen::default();
    let started = Instant::now();
    let (mut calm, mut replaced) = (0, false);
    let enough = || {
        assert!(started.elapsed() < Duration::from_secs(10));
        let told = screen.count("Request 7: nobody is asking.");
        assert!(told <= 1 + usize::from(replaced), "{}", screen.text());
        if told == 1 + usize::from(replaced) {
            calm += 1;
        }
        if calm == 50 && !replaced {
            // Another one with the same name, and perhaps with the same number.
            fs::remove_file(reviewer.socket(7)).unwrap();
            drop(bound(&reviewer, 7));
            (calm, replaced) = (0, true);
        }
        calm == 50
    };
    sit(
        &reviewer,
        &[7, 8],
        &screen,
        || panic!("nobody asked"),
        enough,
    );
    assert_eq!(screen.count("Request 7: the gate has a question."), 2);
    assert_eq!(screen.count("Request 8"), 0);
}

#[test]
fn a_question_that_nobody_takes_does_not_hide_the_next_one() {
    let root = Directory::new();
    let c = configured(&root);
    let (_, reviewer) = profiles(&root, &c);
    let mut first = Some(bound(&reviewer, 7));
    let mut second = None;
    // Nobody touches the keyboard.
    let (keyboard, input) = UnixStream::pair().unwrap();
    let screen = Screen::default();
    let mut output = screen.clone();
    let started = Instant::now();
    let enough = || {
        assert!(started.elapsed() < Duration::from_secs(10));
        if screen.count("Request 7: the gate has a question.") == 1 && first.take().is_some() {
            fs::remove_file(reviewer.socket(7)).unwrap();
            second = Some(bound(&reviewer, 8));
        }
        screen.count("Request 8: the gate has a question.") == 1
    };
    let about = BTreeSet::from([7, 8]);
    attend(&reviewer, &about, &now, &lines(input), &mut output, enough).unwrap();
    assert_eq!(screen.count("Request 7 is no longer open."), 1);
    drop((keyboard, second));
}
impl Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A yes counts only for a limited time after the gate has shown its question. So nobody
/// fetches it for a person who may not even be there.
#[test]
fn a_question_is_not_fetched_before_the_person_presses_enter() {
    let root = Directory::new();
    let c = configured(&root);
    let (_, mut reviewer) = profiles(&root, &c);
    // This gate listens and says nothing, so the conversation ends after this time.
    reviewer.runtime_ms = 50;
    let gate = bound(&reviewer, 7);
    gate.set_nonblocking(true).unwrap();
    let (mut keyboard, input) = UnixStream::pair().unwrap();
    let screen = Screen::default();
    let mut output = screen.clone();
    let started = Instant::now();
    let mut waited = 0;
    let enough = || {
        assert!(started.elapsed() < Duration::from_secs(10));
        waited += screen.count("Press Enter to read it.");
        if waited <= 50 {
            let nobody = gate.accept().unwrap_err();
            assert_eq!(nobody.kind(), io::ErrorKind::WouldBlock);
        }
        if waited == 50 {
            keyboard.write_all(b"\n").unwrap();
        }
        screen.count("timed out") == 1
    };
    let about = BTreeSet::from([7]);
    attend(&reviewer, &about, &now, &lines(input), &mut output, enough).unwrap();
    assert!(gate.accept().is_ok());
}

#[test]
fn a_gate_that_is_another_process_than_expected_ends_the_wait() {
    let root = Directory::new();
    let c = configured(&root);
    let own = credentials().pid();
    for (gate, expected) in [(own, true), (own + 1, false)] {
        let mut reviewer = person_of(&root, &c, gate);
        reviewer.runtime_ms = 50;
        let listening = bound(&reviewer, 7);
        let mut screen = Screen::default();
        let about = BTreeSet::from([7]);
        let enter = lines(Cursor::new(b"\n"));
        let ended = attend(&reviewer, &about, &now, &enter, &mut screen, || false);
        assert_eq!(screen.count("Press Enter to read it."), 1);
        // The right one is talked to, and has no question here.
        assert_eq!(screen.count("timed out"), usize::from(expected));
        if expected {
            assert_eq!(ended, Ok(()));
        } else {
            assert!(ended.unwrap_err().contains("Credentials"));
        }
        drop(listening);
        fs::remove_file(reviewer.socket(7)).unwrap();
    }
}

#[test]
fn it_ends_with_the_input_and_refuses_a_folder_that_others_can_write_to() {
    let root = Directory::new();
    let c = configured(&root);
    let (_, reviewer) = profiles(&root, &c);
    let socket = bound(&reviewer, 7);
    let about = BTreeSet::from([7]);
    let mut screen = Screen::default();
    let nothing = || lines(Cursor::new(b"half a line"));
    attend(&reviewer, &about, &now, &nothing(), &mut screen, || false).unwrap();
    assert_eq!(screen.count("The input has ended"), 1);
    let path = reviewer.socket(7);
    let folder = path.parent().unwrap();
    let before = fs::metadata(folder).unwrap().permissions();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o770)).unwrap();
    let refused = attend(&reviewer, &about, &now, &nothing(), &mut screen, || false);
    fs::set_permissions(folder, before).unwrap();
    assert!(refused.unwrap_err().contains("write access"));
    // Something else than a socket at its place is not passed over in silence either.
    drop(socket);
    fs::remove_file(&path).unwrap();
    fs::write(&path, b"").unwrap();
    let refused = attend(&reviewer, &about, &now, &nothing(), &mut screen, || false);
    assert!(refused.unwrap_err().contains("is not a socket"));
}

#[test]
fn lines_and_request_numbers_are_taken_whole_or_not_at_all() {
    // The end of a line that is too long must not look like a line of its own.
    let mut long = vec![b'x'; 512];
    long.extend(b"APPROVE 7\r\nREJECT 7\r\n\nAPPROVE");
    let mut input = Cursor::new(long);
    let expected: [Option<&[u8]>; 4] = [Some(b""), Some(b"REJECT 7"), Some(b""), None];
    for line in expected {
        assert_eq!(typed(&mut input).unwrap().as_deref(), line);
    }
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|&name| name.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        requests(&names(&["8", "7", "8"])),
        Ok(BTreeSet::from([7, 8]))
    );
    for wrong in [&[][..], &["0"], &["7", "eight"], &["-7"], &["7", ""]] {
        assert!(requests(&names(wrong)).is_err(), "{wrong:?}");
    }
}
