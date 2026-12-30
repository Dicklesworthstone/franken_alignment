//! The one way in which a service of this command opens a socket.
use super::{debug, nonce};
use fa_reference::action::consequence::oversight::actor_peer::PeerPolicy;
use std::fs;
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::{Path, PathBuf};

/// How many strangers one turn sends away. With one at a time, a crowd of them could
/// keep the expected process waiting.
const STRANGERS_PER_TURN: usize = 32;

pub(crate) struct BoundSocket {
    pub(super) listener: UnixListener,
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl BoundSocket {
    /// Others connect as soon as they see the name of a socket. So a new one
    /// first gets a name that nobody waits for. It gets its own only when it
    /// accepts connections and nobody but `owner`, a user and a group, can use it.
    pub(super) fn bind(path: &Path, owner: Option<(u32, u32)>) -> Result<Self, String> {
        // A name can be longer than an address. Such a socket would exist and
        // nobody could connect to it.
        SocketAddr::from_pathname(path).map_err(debug)?;
        let random = nonce()?;
        let hidden = path
            .parent()
            .ok_or("a socket needs a directory")?
            .join(format!(".{:02x}{:02x}", random[0], random[1]));
        let listener = UnixListener::bind(&hidden).map_err(debug)?;
        // From here on, `drop` removes what this call created, and only that.
        let meta = fs::symlink_metadata(&hidden).map_err(debug)?;
        let mut socket = Self {
            listener,
            path: hidden,
            device: meta.dev(),
            inode: meta.ino(),
        };
        socket.listener.set_nonblocking(true).map_err(debug)?;
        if let Some(owner) = owner {
            if !meta.file_type().is_socket() || (meta.uid(), meta.gid()) != owner {
                return Err("new socket has unexpected ownership or type".into());
            }
            fs::set_permissions(&socket.path, fs::Permissions::from_mode(0o660)).map_err(debug)?;
        }
        // This never replaces anything. An existing file, stale socket or
        // symlink stays as it is, and the service does not start.
        fs::hard_link(&socket.path, path)
            .map_err(|error| format!("cannot open the socket {}: {error:?}", path.display()))?;
        let hidden = std::mem::replace(&mut socket.path, path.to_owned());
        fs::remove_file(hidden).map_err(debug)?;
        Ok(socket)
    }

    /// The next connection of the one process that a service waits for. The AI may be
    /// able to connect as well. It is sent away before anything is read, and it must
    /// not use up what the expected process needs. So the caller counts only what this
    /// returns. `None` says that nobody else is waiting, or not for this turn.
    pub(super) fn next_from(
        &self,
        expected: PeerPolicy,
        name: &str,
        turned_away: &mut u64,
    ) -> io::Result<Option<UnixStream>> {
        for _ in 0..STRANGERS_PER_TURN {
            match self.listener.accept() {
                Ok((socket, _)) if expected.verify_or_end(&socket).is_ok() => {
                    return Ok(Some(socket));
                }
                Ok(_) => {
                    *turned_away += 1;
                    if *turned_away == 1 {
                        eprintln!("Somebody who is not the {name} tried to connect to its socket");
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::Interrupted
                            | io::ErrorKind::ConnectionAborted
                    ) =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }
}

impl Drop for BoundSocket {
    fn drop(&mut self) {
        if let Ok(meta) = fs::symlink_metadata(&self.path)
            && meta.file_type().is_socket()
            && (meta.dev(), meta.ino()) == (self.device, self.inode)
            && let Err(error) = fs::remove_file(&self.path)
        {
            eprintln!("Socket cleanup: {error:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::action::consequence::oversight::actor_peer::PeerCredentials;
    use std::io::{Read, Write};
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("fa-socket-{}-{number}", std::process::id());
            Self(crate::test_directory::create(name))
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
        fn owner(&self) -> (u32, u32) {
            let meta = fs::metadata(&self.0).unwrap();
            // A new file may get the group of its directory or of its creator.
            fs::write(self.0.join("probe"), b"").unwrap();
            let group = fs::metadata(self.0.join("probe")).unwrap().gid();
            fs::remove_file(self.0.join("probe")).unwrap();
            (meta.uid(), group)
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_socket_is_ready_as_soon_as_its_name_can_be_seen() {
        let root = Directory::new();
        let owner = root.owner();
        for round in 0..200 {
            let path = root.0.join(format!("{round}.sock"));
            let client = {
                let path = path.clone();
                std::thread::spawn(move || {
                    let started = Instant::now();
                    let meta = loop {
                        if let Ok(meta) = fs::symlink_metadata(&path) {
                            break meta;
                        }
                        assert!(started.elapsed() < Duration::from_secs(20));
                        std::hint::spin_loop();
                    };
                    (meta.mode() & 0o777, UnixStream::connect(&path))
                })
            };
            let socket = BoundSocket::bind(&path, Some(owner)).unwrap();
            let (mode, stream) = client.join().unwrap();
            assert_eq!(mode, 0o660, "round {round}");
            stream.unwrap_or_else(|error| panic!("round {round}: {error}"));
            drop(socket);
        }
        assert!(root.names().is_empty());
    }

    #[test]
    fn whatever_has_the_name_already_stays_and_the_socket_is_not_opened() {
        let root = Directory::new();
        let path = root.0.join("one.sock");
        let occupants: [fn(&Path); 3] = [
            |path| drop(UnixListener::bind(path).unwrap()),
            |path| fs::write(path, b"not a socket").unwrap(),
            |path| symlink("nowhere", path).unwrap(),
        ];
        for occupy in occupants {
            occupy(&path);
            let before = fs::symlink_metadata(&path).unwrap();
            let error = BoundSocket::bind(&path, Some(root.owner())).err().unwrap();
            assert!(error.contains("one.sock"), "{error}");
            let after = fs::symlink_metadata(&path).unwrap();
            assert_eq!(
                (after.ino(), after.mode(), after.len()),
                (before.ino(), before.mode(), before.len())
            );
            assert_eq!(root.names(), ["one.sock"]);
            fs::remove_file(&path).unwrap();
        }
        drop(BoundSocket::bind(&path, Some(root.owner())).unwrap());
        assert!(root.names().is_empty());
    }

    #[test]
    fn a_wrong_owner_or_a_name_too_long_for_a_connection_leaves_nothing() {
        let root = Directory::new();
        let path = root.0.join("one.sock");
        let (user, group) = root.owner();
        for wrong in [(user + 1, group), (user, group + 1)] {
            assert!(BoundSocket::bind(&path, Some(wrong)).is_err());
        }
        assert!(BoundSocket::bind(&root.0.join("x".repeat(100)), None).is_err());
        assert!(root.names().is_empty());
    }

    #[test]
    fn strangers_are_sent_away_and_the_expected_process_gets_in() {
        let root = Directory::new();
        let path = root.0.join("one.sock");
        let socket = BoundSocket::bind(&path, None).unwrap();
        let connect = || {
            let stream = crate::test_directory::connect(&path);
            let limit = Some(Duration::from_secs(10));
            stream.set_read_timeout(limit).unwrap();
            stream
        };
        let (pair, _other) = UnixStream::pair().unwrap();
        let me = PeerCredentials::observe(&pair).unwrap();
        let process = |pid| PeerPolicy::new(me.uid(), me.gid(), Some(pid)).unwrap();
        let mut turned_away = 0;
        let mut next = |expected| {
            let next = socket.next_from(expected, "friend", &mut turned_away);
            (next.unwrap(), turned_away)
        };

        let mut crowd: Vec<_> = (0..40).map(|_| connect()).collect();
        for away in [32, 40, 40] {
            let (inside, counted) = next(process(me.pid() + 1));
            assert!(inside.is_none());
            assert_eq!(counted, away);
        }
        for stranger in &mut crowd {
            assert_eq!(stranger.read(&mut [0]).unwrap(), 0);
        }

        // The same process is the expected one now.
        let mut friend = connect();
        let (inside, counted) = next(process(me.pid()));
        inside.unwrap().write_all(b"!").unwrap();
        assert_eq!(friend.read(&mut [0]).unwrap(), 1);
        assert_eq!(counted, 40);
        assert!(next(process(me.pid())).0.is_none());
    }

    #[test]
    fn a_closed_service_removes_its_own_socket_and_no_later_one() {
        let root = Directory::new();
        let path = root.0.join("one.sock");
        let first = BoundSocket::bind(&path, None).unwrap();
        fs::remove_file(&path).unwrap();
        let second = BoundSocket::bind(&path, None).unwrap();
        drop(first);
        UnixStream::connect(&path).unwrap();
        drop(second);
        assert!(root.names().is_empty());
    }
}
