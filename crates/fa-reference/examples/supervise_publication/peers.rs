//! Reviewer-only configuration and Linux credential admission for the runnable
//! command. Contains no helper executable, environment, source path or ledger key.
#[path = "stop_fleet.rs"]
pub mod fleet;
#[path = "stop_peer.rs"]
pub mod stop;
use super::config::{CLOCK_DOMAIN, Config, debug, read_regular};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::ReviewerConnection;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewerClient, ReviewerExpectation,
};
#[cfg(target_os = "linux")]
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::peer::{
    PeerPolicy, ReviewerPeerAdmission, ReviewerPeerError, VerifiedReviewerSocket,
    control::StopClient,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanRequest, FileHumanReviewer, FileOversight,
};
use fa_reference::action::{Purpose, Scope};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Component, Path, PathBuf};
#[cfg(target_os = "linux")]
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
#[cfg(target_os = "linux")]
use std::time::Duration;

const MAX_PROFILE_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug)]
struct Identity {
    uid: u32,
    gid: u32,
    pid: Option<u32>,
}
impl Identity {
    #[cfg(target_os = "linux")]
    fn policy(self) -> Result<PeerPolicy, String> {
        PeerPolicy::new(self.uid, self.gid, self.pid).map_err(debug)
    }
}

/// One socket, told apart from every other one that had the same name before. A file
/// system may give a new file the number of a removed one, so its time belongs to it.
pub(crate) type SocketId = (u64, u64, i64, i64);

/// Public to the independent reviewer but never supplied by an actor or offer.
/// Logical audience and kernel identities are separate, independently checked.
#[derive(Clone, Debug)]
pub struct PeerProfile {
    pub expected: ReviewerExpectation,
    pub runtime_ms: u64,
    pub poll_ms: u64,
    directory: PathBuf,
    supervisor: Identity,
    reviewer: Identity,
    candidates: u32,
}
/// How far the one attempt to reach a stop socket has come.
#[cfg(target_os = "linux")]
pub(crate) enum StopAttempt<S> {
    Done(Result<StopClient<S>, String>),
    Running(Receiver<Result<StopClient<S>, String>>),
}
impl PeerProfile {
    /// Compare independent role admissions without disclosing any live handle.
    #[cfg(target_os = "linux")]
    pub(crate) fn reviewer_policy(
        &self,
    ) -> Result<fa_reference::action::consequence::oversight::actor_peer::PeerPolicy, String> {
        fa_reference::action::consequence::oversight::actor_peer::PeerPolicy::new(
            self.reviewer.uid,
            self.reviewer.gid,
            self.reviewer.pid,
        )
        .map_err(debug)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn supervisor_policy(
        &self,
    ) -> Result<fa_reference::action::consequence::oversight::actor_peer::PeerPolicy, String> {
        fa_reference::action::consequence::oversight::actor_peer::PeerPolicy::new(
            self.supervisor.uid,
            self.supervisor.gid,
            self.supervisor.pid,
        )
        .map_err(debug)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        supported()?;
        Self::decode(&read_regular(path, MAX_PROFILE_BYTES)?)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        supported()?;
        let json = strict_json::parse(
            bytes,
            Limits {
                max_bytes: MAX_PROFILE_BYTES,
                max_depth: 4,
                max_items: 64,
                max_string_bytes: 4096,
            },
        )
        .map_err(debug)?;
        let root = object(
            &json,
            &[
                "version",
                "clock",
                "scope",
                "reviewer_id",
                "socket_directory",
                "supervisor",
                "reviewer",
                "candidate_limit",
                "runtime_ms",
                "poll_ms",
            ],
        )?;
        if number(root, "version")? != 1 || root["clock"].as_str() != Some("unix_milliseconds") {
            return Err("unsupported peer profile version or clock".into());
        }
        let fields = object(
            &root["scope"],
            &["tenant", "principal", "run", "branch", "authority"],
        )?;
        let scope = Scope {
            tenant: number(fields, "tenant")?,
            principal: number(fields, "principal")?,
            run: number(fields, "run")?,
            branch: number(fields, "branch")?,
            authority: number(fields, "authority")?,
            purpose: Purpose::Effect,
        };
        let expected = ReviewerExpectation {
            scope,
            reviewer: number(root, "reviewer_id")?,
            clock_domain: CLOCK_DOMAIN,
        };
        if [
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
            expected.reviewer,
        ]
        .contains(&0)
        {
            return Err("peer profile audience identifiers must be nonzero".into());
        }
        let directory = PathBuf::from(
            root["socket_directory"]
                .as_str()
                .ok_or("socket_directory must be text")?,
        );
        if !directory.is_absolute()
            || directory
                .components()
                .any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
            || directory.as_os_str().as_encoded_bytes().contains(&0)
        {
            return Err("socket_directory must be an absolute normalized path without NUL".into());
        }
        let supervisor = identity(&root["supervisor"])?;
        let reviewer = identity(&root["reviewer"])?;
        let candidates = u32::try_from(number(root, "candidate_limit")?).map_err(debug)?;
        #[cfg(target_os = "linux")]
        {
            supervisor.policy()?;
            ReviewerPeerAdmission::new(reviewer.policy()?, candidates).map_err(debug)?;
        }
        let runtime_ms = number(root, "runtime_ms")?;
        let poll_ms = number(root, "poll_ms")?;
        if runtime_ms == 0
            || runtime_ms > 3_600_000
            || poll_ms == 0
            || poll_ms > 1000
            || poll_ms > runtime_ms
        {
            return Err("peer timing must be finite: runtime 1..=3600000 ms and poll 1..=1000 ms within runtime".into());
        }
        Ok(Self {
            expected,
            runtime_ms,
            poll_ms,
            directory,
            supervisor,
            reviewer,
            candidates,
        })
    }

    pub fn check_host(&self, config: &Config) -> Result<(), String> {
        supported()?;
        if self.expected.reviewer != config.profile.human.reviewer_id
            || self.expected.scope != config.profile.delivery.scope
            || self.expected.clock_domain != config.profile.delivery.clock_domain
        {
            return Err(
                "reviewer profile does not match the independently configured authority audience"
                    .into(),
            );
        }
        self.check_directory()
    }

    /// The directory must be preprovisioned, owned by the declared supervisor,
    /// and not writable by group or others. Group traversal is an operator choice
    /// enabling a separate reviewer UID without exposing the 0700 ledger directory.
    pub fn check_directory(&self) -> Result<(), String> {
        let meta = fs::symlink_metadata(&self.directory).map_err(debug)?;
        if !meta.is_dir()
            || meta.file_type().is_symlink()
            || meta.mode() & 0o022 != 0
            || meta.uid() != self.supervisor.uid
            || meta.gid() != self.supervisor.gid
        {
            return Err("reviewer socket directory must be supervisor-owned with the declared group and no group/other write access".into());
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn socket_folder(&self) -> &Path {
        &self.directory
    }
    pub fn socket(&self, request: u64) -> PathBuf {
        self.directory.join(format!("review-{request}.sock"))
    }

    /// Connect ONCE to the original stop endpoint and authenticate this exact
    /// socket before reading an offer. UnixStream::connect is synchronous;
    /// nonblocking protocol I/O begins only after credential verification.
    #[cfg(target_os = "linux")]
    pub fn connect_stop_client(&self, operation: u64) -> Result<StopClient<UnixStream>, String> {
        if operation == 0 {
            return Err("stop operation must be nonzero".into());
        }
        self.check_directory()?;
        let stream = UnixStream::connect(crate::workflow::control::socket_path(self, operation))
            .map_err(|error| format!("no stop confirmation: {error}"))?;
        let verified =
            VerifiedReviewerSocket::verify(stream, self.supervisor.policy()?).map_err(debug)?;
        verified
            .into_stop_client(self.expected, operation)
            .map_err(debug)
    }

    /// The kernel holds a connection back while the queue of a hung service is full,
    /// and nothing in this process can interrupt that. So the one attempt has a thread
    /// of its own, and whoever asked for it can go on. An attempt that outlives its
    /// deadline closes whatever connection it still gets. It never sends anything.
    #[cfg(target_os = "linux")]
    pub(crate) fn begin_stop_client(&self, operation: u64) -> StopAttempt<UnixStream> {
        let (tell, hear) = mpsc::channel();
        let profile = self.clone();
        let attempt = std::thread::Builder::new()
            .name("stop-connect".into())
            .spawn(move || {
                // After the deadline nobody listens, and the connection closes here.
                let _ = tell.send(profile.connect_stop_client(operation));
            });
        if attempt.is_err() {
            // An attempt that can hang is better than none.
            return StopAttempt::Done(self.connect_stop_client(operation));
        }
        // It normally takes no time, and then nobody waits for the next round.
        match hear.recv_timeout(Duration::from_millis(5)) {
            Ok(result) => StopAttempt::Done(result),
            Err(RecvTimeoutError::Timeout) => StopAttempt::Running(hear),
            Err(RecvTimeoutError::Disconnected) => {
                StopAttempt::Done(Err("the attempt to connect ended without a result".into()))
            }
        }
    }

    /// The user and group that every socket in the protected directory belongs to.
    pub fn owner(&self) -> (u32, u32) {
        (self.supervisor.uid, self.supervisor.gid)
    }

    /// The socket at which the gate asks about this request, if there is one now.
    pub(crate) fn open_socket(&self, request: u64) -> Result<Option<SocketId>, String> {
        supported()?;
        self.check_directory()?;
        let path = self.socket(request);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_socket() => Ok(Some((
                meta.dev(),
                meta.ino(),
                meta.ctime(),
                meta.ctime_nsec(),
            ))),
            Ok(_) => Err(format!("{path:?} is not a socket")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(debug(error)),
        }
    }

    /// Connect once. `None` if nobody listens there any more. Whoever does listen must
    /// still be the right one.
    pub(crate) fn connect_client_if_open(
        &self,
        request: u64,
    ) -> Result<Option<ReviewerClient<UnixStream>>, String> {
        let mut gone = false;
        let client = self.connect_client_using(request, |path| {
            UnixStream::connect(path).inspect_err(|error| {
                gone = matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                );
            })
        });
        match client {
            Err(_) if gone => Ok(None),
            client => client.map(Some),
        }
    }

    pub fn connect_client(&self, request: u64) -> Result<ReviewerClient<UnixStream>, String> {
        self.connect_client_using(request, |path| UnixStream::connect(path))
    }

    // A test can ask before the service has opened its socket. It waits within
    // its existing deadline, then uses the SAME directory, kernel peer and
    // audience checks as the operator. Admission failures are never retried.
    #[cfg(test)]
    pub(crate) fn connect_client_waiting(
        &self,
        request: u64,
        limit: std::time::Duration,
    ) -> Result<ReviewerClient<UnixStream>, String> {
        let started = std::time::Instant::now();
        self.connect_client_using(request, |path| {
            loop {
                if started.elapsed() >= limit {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                match UnixStream::connect(path) {
                    Ok(stream) => return Ok(stream),
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                        ) =>
                    {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Err(error) => return Err(error),
                }
            }
        })
    }

    fn connect_client_using(
        &self,
        request: u64,
        connect: impl FnOnce(&Path) -> std::io::Result<UnixStream>,
    ) -> Result<ReviewerClient<UnixStream>, String> {
        supported()?;
        if request == 0 {
            return Err("review request must be nonzero".into());
        }
        self.check_directory()?;
        #[cfg(target_os = "linux")]
        {
            let stream = connect(&self.socket(request)).map_err(debug)?;
            let verified =
                VerifiedReviewerSocket::verify(stream, self.supervisor.policy()?).map_err(debug)?;
            eprintln!("Verified supervisor connection: {:?}", verified.peer());
            verified.into_client(self.expected).map_err(debug)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("Linux peer credential verification is required".into())
        }
    }
}

/// An accepted raw legacy stream or the opaque checked socket. The checked
/// variant is never extracted into raw transport or retried after a refusal.
pub enum ReviewStream {
    Legacy(UnixStream),
    #[cfg(target_os = "linux")]
    Checked(VerifiedReviewerSocket),
}
impl ReviewStream {
    pub fn into_connection(
        self,
        host: &FileOversight,
        reviewer: &FileHumanReviewer,
        request: FileHumanRequest,
        nonce: [u8; 32],
    ) -> Result<ReviewerConnection<UnixStream>, String> {
        match self {
            Self::Legacy(stream) => {
                ReviewerConnection::from_unix(host, reviewer, request, stream, nonce).map_err(debug)
            }
            #[cfg(target_os = "linux")]
            Self::Checked(socket) => socket
                .into_connection(host, reviewer, request, nonce)
                .map_err(debug),
        }
    }
}

pub struct Admission {
    #[cfg(target_os = "linux")]
    gate: Option<ReviewerPeerAdmission>,
}
impl Admission {
    pub fn new(profile: Option<&PeerProfile>) -> Result<Self, String> {
        if profile.is_some() {
            supported()?;
        }
        #[cfg(target_os = "linux")]
        {
            Ok(Self {
                gate: profile
                    .map(|p| {
                        ReviewerPeerAdmission::new(p.reviewer.policy()?, p.candidates)
                            .map_err(debug)
                    })
                    .transpose()?,
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self {})
        }
    }
    /// The offer to the last admitted reviewer was withdrawn and its connection
    /// is gone. One more reviewer may connect, from the ORIGINAL allowance.
    pub fn reopen(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(gate) = &mut self.gate {
            gate.release_admitted();
        }
    }
    /// None means this candidate was rejected without any evidence or decision
    /// processing. The host keeps accepting under its ORIGINAL deadline. The last
    /// rejection consumes the quota and fails instead of weakening the rule.
    pub fn admit(&mut self, stream: UnixStream) -> Result<Option<ReviewStream>, String> {
        #[cfg(target_os = "linux")]
        if let Some(gate) = &mut self.gate {
            return match gate.admit(stream) {
                Ok(socket) => {
                    eprintln!("Verified reviewer connection: {:?}", socket.peer());
                    Ok(Some(ReviewStream::Checked(socket)))
                }
                Err(ReviewerPeerError::Credentials(std::io::ErrorKind::PermissionDenied)) => {
                    eprintln!(
                        "Rejected reviewer process credentials; attempted={}",
                        gate.status().attempted
                    );
                    if gate.exhausted() {
                        Err(
                            "reviewer candidate quota exhausted; no review decision accepted"
                                .into(),
                        )
                    } else {
                        Ok(None)
                    }
                }
                Err(error) => Err(debug(error)),
            };
        }
        Ok(Some(ReviewStream::Legacy(stream)))
    }
}
fn supported() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        Ok(())
    } else {
        Err("reviewer peer profile requires Linux; no unchecked fallback".into())
    }
}
fn object<'a>(value: &'a Json, fields: &[&str]) -> Result<&'a BTreeMap<String, Json>, String> {
    let Json::Object(object) = value else {
        return Err("peer profile expects an object".into());
    };
    if object.len() != fields.len() || fields.iter().any(|field| !object.contains_key(*field)) {
        return Err("peer profile has missing or unsupported fields".into());
    }
    Ok(object)
}
fn number(object: &BTreeMap<String, Json>, field: &str) -> Result<u64, String> {
    object[field]
        .as_u64()
        .ok_or_else(|| format!("{field} must be an unsigned integer"))
}
fn identity(value: &Json) -> Result<Identity, String> {
    let fields = object(value, &["uid", "gid", "pid"])?;
    let uid = u32::try_from(number(fields, "uid")?).map_err(debug)?;
    let gid = u32::try_from(number(fields, "gid")?).map_err(debug)?;
    // Explicit null is required to choose UID/GID-only matching. Missing PID is
    // not silently interpreted as a wildcard.
    let pid = match &fields["pid"] {
        Json::Null => None,
        number => Some(
            u32::try_from(
                number
                    .as_u64()
                    .ok_or("pid must be null or an unsigned integer")?,
            )
            .map_err(debug)?,
        ),
    };
    Ok(Identity { uid, gid, pid })
}
