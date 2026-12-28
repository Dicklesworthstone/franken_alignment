//! Optional exact-predicate ingress beside the ORIGINAL live actor service.
//! Bootstrap is an explicit supervisor operation. Query turns cannot read source,
//! observe owner time, append journal events, launch helpers or issue new grants.
#[path = "precheck/profile.rs"]
mod profile;
pub(super) use profile::Settings;
#[path = "precheck/client.rs"]
pub(super) mod client;
#[path = "precheck/schedule.rs"]
pub(super) mod schedule;

use super::{
    BoundSocket, Config, Deadline, Duration, ElapsedTick, FileOversight, FileSupervisedDriver,
    Instant, PeerProfile, Profile, debug, io, plus,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::LearnedTextRelease;
use fa_reference::action::consequence::delivery::persistent::requests::actor::precheck_wire::{
    FilePrecheckPeerSession, FilePrecheckWire, MAX_PRECHECK_FRAME_BYTES,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileActorPrecheckPort, FilePrecheckDisclosure,
};
use fa_reference::action::consequence::oversight::actor::ActorProposal;
use fa_reference::action::consequence::oversight::actor_peer::PeerRefusal;
use fa_reference::action::consequence::oversight::actor_transport::DriveBudget;
use fa_reference::action::consequence::oversight::actor_wire::{ChannelState, CloseReason};
use fa_reference::action::consequence::oversight::policy_state::ObservationLease;

struct Active {
    socket: BoundSocket,
    session: FilePrecheckPeerSession,
    disclosure: FilePrecheckDisclosure,
    port: FileActorPrecheckPort,
}

#[derive(Clone, Copy)]
enum Selection<'a> {
    Ordinary,
    Learned(LearnedTextRelease),
    Generated(&'a ActorProposal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Retirement {
    SupervisorEnded,
    OwnerChanged,
    ClockMovedBack,
    Expired,
    CandidateLimit,
    ConnectionLimit,
    ExchangeLimit,
    TransportFailure,
}

pub(super) struct Service {
    active: Option<Active>,
    revision: u64,
    lease: ObservationLease,
    last_tick: ElapsedTick,
    logical_end: ElapsedTick,
    started: Instant,
    wall: Duration,
    candidates: u64,
    candidate_limit: u64,
    frames: usize,
    retirement: Option<Retirement>,
}

/// The selected learned-release port has no raw-policy or cache fallback. Its
/// query evaluates the original cumulative frame through the native builder.
pub(super) fn check_learned(settings: &Settings) -> Result<(), String> {
    if settings.cache.is_some() || settings.full_policy {
        return Err(
            "learned release precheck requires the explicit v1 exact-predicate profile".into(),
        );
    }
    Ok(())
}

pub(super) fn check_generated(settings: &Settings) -> Result<(), String> {
    if settings.cache.is_some() || settings.full_policy {
        return Err(
            "native generated precheck requires the explicit v1 exact-predicate profile".into(),
        );
    }
    Ok(())
}

pub(super) fn check_owner_epoch(settings: &Settings, host: &FileOversight) -> Result<(), String> {
    if host.inspect().control.ledger.epoch != settings.expected_policy_epoch {
        return Err("precheck expected policy epoch does not match the original owner".into());
    }
    Ok(())
}

impl Service {
    /// One source/time bootstrap, one native grant, one finite peer session.
    /// Call only for a new selected ordinary request after independent stop has
    /// been installed. Source/clock work belongs to bootstrap, never to a query.
    pub(super) fn start<F>(
        settings: &Settings,
        actor: &Profile,
        reviewer: &PeerProfile,
        config: &mut Config,
        driver: &mut FileSupervisedDriver,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<Self, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        Self::start_selected(
            settings,
            actor,
            reviewer,
            config,
            driver,
            deadline,
            time,
            Selection::Ordinary,
        )
    }

    /// Start after original learned generation/Finish preparation and before its
    /// selected actor admission. The separate Stop service must already be live.
    pub(super) fn start_learned<F>(
        settings: &Settings,
        actor: &Profile,
        reviewer: &PeerProfile,
        config: &mut Config,
        driver: &mut FileSupervisedDriver,
        deadline: &Deadline,
        time: &mut F,
        release: LearnedTextRelease,
    ) -> Result<Self, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        check_learned(settings)?;
        Self::start_selected(
            settings,
            actor,
            reviewer,
            config,
            driver,
            deadline,
            time,
            Selection::Learned(release),
        )
    }

    /// Disclose the selected ORIGINAL native source reference after completed
    /// generation or receipt-grounded Finish preparation. This never advances
    /// inference or grants arbitrary-payload intake to the generated actor.
    pub(super) fn start_generated<F>(
        settings: &Settings,
        actor: &Profile,
        reviewer: &PeerProfile,
        config: &mut Config,
        driver: &mut FileSupervisedDriver,
        deadline: &Deadline,
        time: &mut F,
        intent: &ActorProposal,
    ) -> Result<Self, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        check_generated(settings)?;
        Self::start_selected(
            settings,
            actor,
            reviewer,
            config,
            driver,
            deadline,
            time,
            Selection::Generated(intent),
        )
    }

    fn start_selected<F>(
        settings: &Settings,
        actor: &Profile,
        reviewer: &PeerProfile,
        config: &mut Config,
        driver: &mut FileSupervisedDriver,
        deadline: &Deadline,
        time: &mut F,
        selection: Selection<'_>,
    ) -> Result<Self, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        settings.check_host(config, actor, reviewer)?;
        {
            let host = driver.supervisor().host().map_err(debug)?;
            check_owner_epoch(settings, &host)?;
        }
        let started = Instant::now();
        let runtime_ms = settings.runtime_ms.min(actor.runtime_ms);
        let wall = Duration::from_millis(runtime_ms)
            .min(deadline.wall.saturating_sub(deadline.started.elapsed()));
        let start = time();
        deadline.check(start)?;
        if wall.is_zero() {
            return Err("precheck bootstrap deadline reached".into());
        }
        let requested_end = plus(start, runtime_ms)?.min(deadline.logical);

        driver
            .prepare_file_intake(&mut config.source, &mut *time)
            .result
            .map_err(|error| format!("precheck source reading failed: {error:?}"))?;
        let now = time();
        deadline.check(now)?;
        if now < start || now >= requested_end || started.elapsed() >= wall {
            return Err("precheck bootstrap exceeded its original clock or elapsed bound".into());
        }
        let (revision, lease) = {
            let host = driver.supervisor().host().map_err(debug)?;
            let current = host.inspect();
            if current.control.ledger.epoch != settings.expected_policy_epoch {
                return Err("precheck policy epoch changed during bootstrap".into());
            }
            if now
                < current
                    .control
                    .ledger
                    .elapsed
                    .ok_or("precheck owner clock is unavailable")?
            {
                return Err("precheck clock moved behind the acknowledged source capture".into());
            }
            let lease = host
                .capture_file_policy_state()
                .map_err(|error| format!("precheck source state is unavailable: {error:?}"))?
                .lease()
                .ok_or("precheck requires the original timed source observation")?;
            lease
                .validate_at(now)
                .map_err(|error| format!("precheck source lease: {error:?}"))?;
            (host.revision(), lease)
        };
        // One owner-bound cache and one native grant for the selected lifetime.
        // No request or reconnect can change disclosure or replenish work.
        let cache = settings
            .cache
            .map(|limits| driver.supervisor().precheck_cache(limits).map_err(debug))
            .transpose()?;
        let (wire, disclosure, port) = if let Selection::Learned(release) = selection {
            let (port, disclosure) = driver
                .supervisor()
                .disclose_learned_text_stream_precheck(
                    revision,
                    settings.disclosure_id,
                    settings.query_limit,
                    actor.request,
                    release,
                    deadline.logical,
                )
                .map_err(debug)?;
            (
                FilePrecheckWire::new(port.clone(), settings.exchange_limit).map_err(debug)?,
                disclosure,
                port,
            )
        } else if let Selection::Generated(intent) = selection {
            let (port, disclosure) = driver
                .supervisor()
                .disclose_generated_text_precheck(
                    revision,
                    settings.disclosure_id,
                    settings.query_limit,
                    actor.request,
                    intent,
                )
                .map_err(|error| format!("precheck of the generated release: {error:?}"))?;
            (
                FilePrecheckWire::new(port.clone(), settings.exchange_limit).map_err(debug)?,
                disclosure,
                port,
            )
        } else if settings.full_policy {
            let (port, disclosure) = driver
                .supervisor()
                .disclose_full_precheck(
                    revision,
                    settings.disclosure_id,
                    settings.query_limit,
                    cache.as_ref(),
                )
                .map_err(debug)?;
            let exact = port.prechecks();
            (
                FilePrecheckWire::with_policy(port, settings.exchange_limit).map_err(debug)?,
                disclosure,
                exact,
            )
        } else {
            let (port, disclosure) = match cache.as_ref() {
                Some(cache) => driver.supervisor().disclose_exact_precheck_cached(
                    revision,
                    settings.disclosure_id,
                    settings.query_limit,
                    cache,
                ),
                None => driver.supervisor().disclose_exact_precheck(
                    revision,
                    settings.disclosure_id,
                    settings.query_limit,
                ),
            }
            .map_err(debug)?;
            (
                FilePrecheckWire::new(port.clone(), settings.exchange_limit).map_err(debug)?,
                disclosure,
                port,
            )
        };
        let session = FilePrecheckPeerSession::new(
            actor.actor,
            wire,
            MAX_PRECHECK_FRAME_BYTES,
            settings.connection_limit,
        )
        .map_err(debug)?;
        let logical_end = requested_end.min(lease.expires_at());
        // Preallocation and bootstrap may take time. Recheck BEFORE exposing the
        // named listener; nothing may extend the source read-start lease.
        let before_bind = time();
        deadline.check(before_bind)?;
        if before_bind < now || before_bind >= logical_end || started.elapsed() >= wall {
            return Err("precheck bootstrap expired before listener creation".into());
        }
        lease.validate_at(before_bind).map_err(debug)?;
        let socket = settings.socket_profile(actor).bind()?;
        let mut service = Self {
            active: Some(Active {
                socket,
                session,
                disclosure,
                port,
            }),
            revision,
            lease,
            last_tick: before_bind,
            logical_end,
            started,
            wall,
            candidates: 0,
            candidate_limit: settings.candidate_limit,
            frames: 0,
            retirement: None,
        };
        // Binding is synchronous as in the existing service. No accepted socket
        // can be read until the next cooperative deadline/revision checkpoint.
        let after_bind = time();
        if let Some(reason) = service.invalid(driver, after_bind) {
            service.retire_with(reason);
            return Err("precheck listener setup exceeded its original bound".into());
        }
        service.last_tick = after_bind;
        eprintln!(
            "Exact precheck endpoint ready: {:?}; original disclosure={}",
            settings.socket, settings.disclosure_id
        );
        Ok(service)
    }

    /// Bounded sidecar-only scheduling. A rejected peer, truncated frame or lost
    /// response cannot invoke the outer workflow's stop/drain mutation path.
    pub(super) fn checkpoint(&mut self, driver: &FileSupervisedDriver, now: ElapsedTick) {
        if self.retirement.is_some() {
            return;
        }
        if let Some(reason) = self.invalid(driver, now) {
            self.retire_with(reason);
            return;
        }
        self.last_tick = now;
        let active = self.active.as_mut().expect("active precheck service");
        if active.session.status().active.is_none() {
            if self.candidates == self.candidate_limit {
                self.retire_with(Retirement::CandidateLimit);
                return;
            }
            let status = active.session.status();
            if status.connections_admitted == status.connection_limit {
                self.retire_with(Retirement::ConnectionLimit);
                return;
            }
            let socket = match active.socket.listener.accept() {
                Ok((socket, _)) => socket,
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    return;
                }
                Err(_) => {
                    self.retire_with(Retirement::TransportFailure);
                    return;
                }
            };
            self.candidates += 1;
            match active.session.attach(socket) {
                Ok(_) => {}
                Err(PeerRefusal::CredentialsRejected) => {
                    if self.candidates == self.candidate_limit {
                        self.retire_with(Retirement::CandidateLimit);
                    }
                    return;
                }
                Err(_) => {
                    self.retire_with(Retirement::TransportFailure);
                    return;
                }
            }
        }
        let report = match active.session.drive(DriveBudget {
            frames: 1,
            ..DriveBudget::default()
        }) {
            Ok(report) => report,
            Err(_) => {
                self.retire_with(Retirement::TransportFailure);
                return;
            }
        };
        self.frames += report.progress.frames;
        if report.status.failure.is_some() {
            self.retire_with(Retirement::TransportFailure);
        } else if let ChannelState::Closed(reason) = report.status.channel {
            match reason {
                CloseReason::PeerClosed => {
                    active.session.disconnect();
                }
                CloseReason::ExchangeLimit => self.retire_with(Retirement::ExchangeLimit),
                CloseReason::TruncatedFrame
                | CloseReason::FrameTooLarge
                | CloseReason::IoFailure => {
                    self.retire_with(Retirement::TransportFailure);
                }
            }
        }
    }

    /// Retire before effect review or whenever the containing service exits.
    /// This revokes this disclosure and closes only its listener/connections.
    pub(super) fn retire(&mut self) {
        self.retire_with(Retirement::SupervisorEnded);
    }

    /// A weak exact-only view of this SAME finite disclosure. The service keeps
    /// the sole strong custodian; mounting another transport cannot extend its
    /// lifetime or replenish queries, and full-policy literals remain withheld.
    pub(super) fn port(&self) -> Option<FileActorPrecheckPort> {
        self.active.as_ref().map(|active| active.port.clone())
    }

    fn invalid(&self, driver: &FileSupervisedDriver, now: ElapsedTick) -> Option<Retirement> {
        if now < self.last_tick {
            return Some(Retirement::ClockMovedBack);
        }
        if now >= self.logical_end
            || self.lease.validate_at(now).is_err()
            || self.started.elapsed() >= self.wall
        {
            return Some(Retirement::Expired);
        }
        match driver.supervisor().host() {
            Ok(host) if host.revision() == self.revision && host.storage_failure().is_none() => {
                None
            }
            _ => Some(Retirement::OwnerChanged),
        }
    }

    fn retire_with(&mut self, reason: Retirement) {
        let Some(mut active) = self.active.take() else {
            return;
        };
        active.session.revoke();
        self.retirement = Some(reason);
        // Aggregate operator diagnostics only: no proposal, predicate or reply.
        eprintln!(
            "Exact precheck ingress retired: {reason:?}; candidates={}; frames={}; remaining_queries={}",
            self.candidates,
            self.frames,
            active.disclosure.remaining_queries()
        );
        // Drop the sole disclosure custodian and the inode-owned listener.
    }
}

#[cfg(test)]
#[path = "precheck/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "precheck/cache_tests.rs"]
mod cache_tests;

#[cfg(test)]
#[path = "precheck/policy_tests.rs"]
mod policy_tests;
