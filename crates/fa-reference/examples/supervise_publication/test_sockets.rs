//! What a test may ask of the other end of a socket.
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// The other end must have been closed, with nothing sent before that.
///
/// These tests run beside others that start child processes, and a new child
/// holds a copy of every open socket until it execs. For that moment a socket
/// the program has closed still looks open, so wait for the close.
pub(crate) fn assert_closed(socket: &mut UnixStream) {
    socket.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match socket.read(&mut [0; 1]) {
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(1));
            }
            result => {
                assert_eq!(result.unwrap(), 0, "bytes were sent before the close");
                return;
            }
        }
    }
}
