//! Private fixture roots with room for real Unix socket addresses. RCH's
//! source-scoped TMPDIR is too deep for the unchanged native path limits.
use std::fs::DirBuilder;
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

pub(crate) fn create(name: String) -> PathBuf {
    let mut parts = Path::new(&name).components();
    assert!(matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none());
    let path = Path::new("/tmp").join(name);
    DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .unwrap_or_else(|error| {
            panic!("create private socket fixture {}: {error}", path.display())
        });
    path
}

/// One more private folder inside a fixture root. `create_dir` follows the
/// umask of the host, and a group-writable folder is refused for a socket.
pub(crate) fn private(path: &Path) {
    DirBuilder::new()
        .mode(0o700)
        .create(path)
        .unwrap_or_else(|error| panic!("create private folder {}: {error}", path.display()));
}

/// Knock at a socket until its queue is full, and leave each time. Whoever comes
/// next has to wait. Returns how many are in the queue.
#[cfg(target_os = "linux")]
pub(crate) fn fill_queue(path: &Path) -> usize {
    let places = std::fs::read_to_string("/proc/sys/net/core/somaxconn").unwrap();
    let knocks = places.trim().parse::<usize>().unwrap() + 1;
    let path = path.to_owned();
    let (tell, hear) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..knocks {
            drop(UnixStream::connect(&path).unwrap());
        }
        tell.send(()).unwrap();
    });
    hear.recv_timeout(Duration::from_secs(30))
        .expect("the queue has fewer places than the kernel says");
    knocks
}

/// Connect to an endpoint that a service in this test opens, however long that
/// takes. A service's own socket accepts connections as soon as its name is
/// there; one that a test binds itself can be refused for a moment.
pub(crate) fn connect(path: impl AsRef<Path>) -> UnixStream {
    let path = path.as_ref();
    let started = Instant::now();
    loop {
        match UnixStream::connect(path) {
            Ok(stream) => return stream,
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) && started.elapsed() < Duration::from_secs(10) =>
            {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(error) => panic!("connect to {}: {error}", path.display()),
        }
    }
}
