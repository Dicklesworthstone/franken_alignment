//! What a test may ask of the other end of a socket.
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

const ERRAND: &str = "FA_TEST_STRANGER";

/// Another process of the same person knocks this often at a socket, one time after the
/// other. Each time it must be sent away without a byte. This returns when it was.
pub(crate) fn strangers(socket: &Path, times: u64) {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "test_sockets::a_stranger_knocks", "--nocapture"])
        .env(ERRAND, format!("{times} {}", socket.display()))
        .output()
        .unwrap();
    let results = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{results}{errors}");
    assert!(results.contains("1 passed"), "{results}");
    assert!(
        results.contains(&format!("sent away {times} times")),
        "{results}"
    );
}

/// The other process of `strangers`. Among the other tests it has no errand.
#[test]
fn a_stranger_knocks() {
    let Ok(errand) = std::env::var(ERRAND) else {
        return;
    };
    let (times, socket) = errand.split_once(' ').unwrap();
    let mut away = 0;
    while away < times.parse::<u64>().unwrap() {
        let mut stream = crate::test_directory::connect(socket);
        let limit = Some(Duration::from_secs(25));
        stream.set_read_timeout(limit).unwrap();
        assert_eq!(stream.read(&mut [0; 1]).unwrap(), 0);
        away += 1;
    }
    println!("sent away {away} times");
}

/// The other end must have been closed, with nothing sent before that.
pub(crate) fn assert_closed(socket: &mut UnixStream) {
    socket.set_nonblocking(true).unwrap();
    let count = read_or_close(socket, &mut [0; 1]).unwrap();
    assert_eq!(count, 0, "bytes were sent before the close");
}

/// Read what the other end sent, or its close (`Ok(0)`), from a socket that does
/// not block.
///
/// These tests run beside others that start child processes, and a new child
/// holds a copy of every open socket until it execs. For that moment a socket
/// the program has closed still looks open, so wait. A socket that stays open
/// gives `WouldBlock` in the end.
pub(crate) fn read_or_close(socket: &mut UnixStream, buffer: &mut [u8]) -> io::Result<usize> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match socket.read(buffer) {
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(1));
            }
            result => return result,
        }
    }
}
