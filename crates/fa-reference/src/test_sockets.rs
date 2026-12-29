//! What a test may ask of the other end of a socket.
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// Read what the other end sent, or its close (`Ok(0)`), from a socket that does
/// not block.
///
/// These tests run beside others that start child processes, and a new child
/// holds a copy of every open socket until it execs. For that moment a closed
/// socket still looks open, so wait. A socket that stays open gives `WouldBlock`
/// in the end.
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
