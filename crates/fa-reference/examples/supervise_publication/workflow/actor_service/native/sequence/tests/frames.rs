//! What must not carry a native sequence on to its next release: a message that breaks off,
//! a Stop that breaks off, and a helper that nobody can confirm is gone.
use super::*;
use std::{
    io::Read,
    net::Shutdown,
    process::Command as Process,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Names the way in which this test program was started, for the test that needs a process
/// of its own.
const CHILDREN: &str = "FA_NATIVE_SEQUENCE_CHILDREN";
const OWN_PROCESS: &str =
    "workflow::actor_service::native::sequence::tests::frames::a_sequence_in_a_process_of_its_own";
/// The bit of SIGCHLD in the masks that Linux shows.
const CHILD_SIGNAL: u64 = 1 << 16;

fn opened(path: PathBuf) -> UnixStream {
    let socket = crate::test_directory::connect(path);
    for set in [UnixStream::set_read_timeout, UnixStream::set_write_timeout] {
        set(&socket, Some(Duration::from_secs(20))).unwrap();
    }
    socket
}

/// Send the first half of a complete message and hang up. The service closes this
/// connection, and never answers on it.
fn half(profile: &Profile, document: &[u8]) {
    let mut socket = opened(profile.socket.clone());
    profile.supervisor.verify(&socket).unwrap();
    socket.write_all(&document[..document.len() / 2]).unwrap();
    socket.shutdown(Shutdown::Write).unwrap();
    let mut answer = Vec::new();
    socket.read_to_end(&mut answer).unwrap();
    assert!(answer.is_empty());
}

/// The second request arrives in half at first. Its actor then sends the same message
/// whole, or never comes back.
struct Broken {
    output: Output,
    comes_back: bool,
    closed: Arc<AtomicBool>,
    halves: Vec<JoinHandle<()>>,
}

impl Write for Broken {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.output.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.output.documents.len() != 1 || self.output.pending.is_empty() {
            return self.output.flush();
        }
        let document = std::mem::take(&mut self.output.pending);
        let profile = self.output.profiles[1].clone();
        let closed = Arc::clone(&self.closed);
        let broken = {
            let (profile, document) = (profile.clone(), document.clone());
            move || {
                half(&profile, &document);
                closed.store(true, Ordering::SeqCst);
            }
        };
        if self.comes_back {
            let whole = document.clone();
            self.output.clients.push(thread::spawn(move || {
                broken();
                actor(profile, whole).join().unwrap()
            }));
        } else {
            self.halves.push(thread::spawn(broken));
        }
        self.output.documents.push(document);
        Ok(())
    }
}

/// Exactly the first release is out, and nothing of a later one is charged or reserved.
fn only_the_first(reader: &Reader, packets: &[Option<ReviewPacket>; 3]) {
    let stream = reader.stream();
    assert_eq!(stream.publication.executions, 1);
    assert_eq!(stream.publication.payload, b"A");
    assert_eq!(stream.publication.control.ledger.reserved, 0);
    assert_eq!(
        stream.publication.control.ledger.charged,
        packets[0].as_ref().unwrap().action().spec().units
    );
    assert_eq!(stream.confirmed, stream.published);
    assert!(!stream.confirmed.finished());
    assert!(stream.pending.is_none());
    assert_eq!(
        stream.publication.stop.unwrap().request().operation,
        REQUESTS[0]
    );
    reader.no_generation(9);
}

#[test]
fn half_a_message_admits_nothing_and_the_whole_one_after_it_goes_on() {
    for comes_back in [false, true] {
        let root = Root::new();
        let (config, entries, reviewer) = selected(&root, true);
        let reader = Reader::new(&config, &entries[0]);
        let output = Output::new(&entries);
        let profiles = output.profiles.clone();
        let closed_early = Arc::new(AtomicBool::new(false));
        let mut output = Broken {
            output,
            comes_back,
            closed: Arc::clone(&closed_early),
            halves: Vec::new(),
        };
        let decision = comes_back.then_some(ReviewDecision::Approve);
        let mut humans = Humans::new(
            &reviewer,
            &reader,
            [Some(ReviewDecision::Approve), decision, decision],
        );
        let result = run(
            config,
            entries,
            &reviewer,
            None,
            || {
                humans.poll();
                // The time of the run is over once the half message has been turned away and
                // nothing follows it.
                let over = !comes_back && closed_early.load(Ordering::SeqCst);
                ElapsedTick(if over { 60_000 } else { 1000 })
            },
            &mut output,
        );
        assert!(closed_early.load(Ordering::SeqCst), "{result:?}");
        for half in output.halves {
            half.join().unwrap();
        }
        assert_eq!(
            output.output.documents.len(),
            if comes_back { 3 } else { 2 }
        );
        let seen = humans.seen;
        let packets = humans.join();
        let replies = output.output.join();
        if comes_back {
            result.unwrap();
            complete(&reader, &replies, &packets);
        } else {
            let error = result.unwrap_err();
            assert!(error.contains("deadline reached"), "{error}");
            assert_eq!(seen, [true, false, false]);
            assert_eq!(replies.len(), 1);
            assert!(executed(&replies[0]));
            // Its text exists, but no request for it was ever taken in.
            assert_eq!(reader.progress(8).numerical.numerical.position, 8);
            assert_eq!(reader.stream().publication.control.ledger.stages.len(), 1);
            only_the_first(&reader, &packets);
        }
        closed(&profiles, &reviewer);
    }
}

/// A person who can stop the run begins to and breaks off. Nobody can say what they meant,
/// so the run ends stopped and does not go on to a person's yes or to the next release.
#[test]
fn a_stop_that_breaks_off_ends_the_sequence_and_admits_no_successor() {
    let root = Root::new();
    let (config, entries, reviewer) = selected(&root, false);
    let reader = Reader::new(&config, &entries[0]);
    let mut output = Output::new(&entries);
    let profiles = output.profiles.clone();
    let mut humans = Humans::new(
        &reviewer,
        &reader,
        [Some(ReviewDecision::Approve), None, None],
    );
    let stop = crate::workflow::control::socket_path(&reviewer, REQUESTS[0]);
    let mut broken = None;
    let result = run(
        config,
        entries,
        &reviewer,
        None,
        || {
            humans.poll();
            if broken.is_none() && reviewer.socket(REQUESTS[1]).exists() {
                assert_eq!(reader.publication().executions, 1);
                let stop = stop.clone();
                broken = Some(thread::spawn(move || {
                    let mut socket = opened(stop);
                    // The offer has begun to arrive: this is a real, admitted session.
                    let mut offer = [0; 1];
                    socket.read_exact(&mut offer).unwrap();
                    socket.write_all(&offer).unwrap();
                }));
            }
            ElapsedTick(1000)
        },
        &mut output,
    );
    broken
        .expect("the second request reached its person")
        .join()
        .unwrap();
    assert!(result.is_err());
    assert_eq!(output.documents.len(), 2);
    assert!(!humans.seen[2]);
    let packets = humans.join();
    let replies = output.join();
    assert!(executed(&replies[0]));
    assert!(!executed(&replies[1]));
    only_the_first(&reader, &packets);
    closed(&profiles, &reviewer);
}

/// Whether ended children can be collected belongs to a whole process, so the test below
/// starts this one in a process of its own.
#[test]
fn a_sequence_in_a_process_of_its_own() {
    let Some(children) = std::env::var_os(CHILDREN) else {
        return;
    };
    let ignored = children == "ignored";
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let mask = status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .unwrap();
    let mask = u64::from_str_radix(mask.trim(), 16).unwrap();
    assert_eq!(mask & CHILD_SIGNAL != 0, ignored);

    let root = Root::new();
    let (config, entries, reviewer) = selected(&root, true);
    let reader = Reader::new(&config, &entries[0]);
    let mut output = Output::new(&entries);
    let profiles = output.profiles.clone();
    let mut humans = Humans::new(&reviewer, &reader, [Some(ReviewDecision::Approve); 3]);
    let result = run(
        config,
        entries,
        &reviewer,
        None,
        || {
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    );
    let seen = humans.seen;
    let packets = humans.join();
    let documents = output.documents.len();
    let replies = output.join();
    if ignored {
        let error = result.unwrap_err();
        assert!(
            error.contains(
                "previous native helper cohort is not confirmed reaped; no successor admitted"
            ),
            "{error}"
        );
        assert_eq!((documents, seen), (1, [true, false, false]));
        assert_eq!(replies.len(), 1);
        assert!(executed(&replies[0]));
        only_the_first(&reader, &packets);
        reader.no_generation(8);
    } else {
        result.unwrap();
        complete(&reader, &replies, &packets);
    }
    closed(&profiles, &reviewer);
}

/// A program that was started with SIGCHLD ignored cannot learn how its children end: the
/// system removes them unseen. The first release is out by then and stays so, but the next
/// one must not begin while the first one's helpers may still be there.
#[test]
fn no_successor_begins_while_a_helper_cannot_be_confirmed_gone() {
    for children in ["collected", "ignored"] {
        let mut program = Process::new("env");
        if children == "ignored" {
            program.arg("--ignore-signal=CHLD");
        }
        let output = program
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", OWN_PROCESS, "--nocapture"])
            .env(CHILDREN, children)
            .output()
            .unwrap();
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && shown.contains("1 passed"),
            "{children}: {shown}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
