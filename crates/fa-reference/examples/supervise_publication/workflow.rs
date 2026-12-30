//! One explicit request through existing actor, helper, reviewer and delivery APIs.
//! This is a synchronous executable consumer, not an alternative executor/ledger.
#[cfg(target_os = "linux")]
#[path = "workflow/actor_service.rs"]
pub(crate) mod actor_service;
#[path = "workflow/continuation.rs"]
pub mod continuation;
#[path = "workflow/control.rs"]
pub(crate) mod control;
#[path = "workflow/held_review.rs"]
mod held_review;
#[path = "workflow/review_session.rs"]
mod review_session;
#[path = "workflow/socket.rs"]
mod socket;

use super::config::{CLOCK_DOMAIN, Config, debug};
use super::peers::{Admission, PeerProfile};
use super::publication::PublicationProfile;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::RecoveryReserve;
use fa_reference::action::consequence::delivery::persistent::observed::driver::evidence::FileReviewLaunch;
use fa_reference::action::consequence::delivery::persistent::observed::driver::topology::DriverTopologyOutcome;
use fa_reference::action::consequence::delivery::persistent::observed::driver::{
    FileDriverEvent, FileDriverPhase, FileSupervisedDriver,
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::CheckedPublication;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::ReviewDecision;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::{
    ReviewerPhase, ReviewerProgress,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanPermit, FileHumanReviewer, FileOversight,
};
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::delivery::{EndpointOutcome, StopRequest};
use fa_reference::action::consequence::oversight::ReviewWindow;
use fa_reference::action::consequence::oversight::actor_wire::{
    ActorWire, Command, WireResponse, decode_command, encode_command,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceError, EvidenceIdentity,
};
use fa_reference::action::consequence::oversight::helper_workers::HelperLimits;
use fa_reference::action::{ActionState, ElapsedTick};
use socket::BoundSocket;
use std::fs::File;
use std::io::{self, Read};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Never synthesize a current time from saved ticks or a restarted Instant.
/// Failure to obtain this clock aborts the command rather than issuing a grant
/// using a default tick. Native time observations reject backward wall-clock jumps.
pub fn clock() -> ElapsedTick {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Unix-millisecond clock is unavailable")
        .as_millis();
    ElapsedTick(u64::try_from(ms).expect("Unix-millisecond clock overflow"))
}
fn plus(now: ElapsedTick, duration: u64) -> Result<ElapsedTick, String> {
    now.0
        .checked_add(duration)
        .map(ElapsedTick)
        .ok_or_else(|| "clock overflow".into())
}
pub(crate) struct Deadline {
    logical: ElapsedTick,
    started: Instant,
    wall: Duration,
}
impl Deadline {
    fn check(&self, now: ElapsedTick) -> Result<(), String> {
        if now >= self.logical || self.started.elapsed() >= self.wall {
            Err("one-shot workflow deadline reached".into())
        } else {
            Ok(())
        }
    }
    /// The same run, but no longer than until `expires`.
    fn until(&self, expires: ElapsedTick) -> Self {
        Self {
            logical: expires.min(self.logical),
            started: self.started,
            wall: self.wall,
        }
    }
}
fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

pub struct RunResult {
    pub response: WireResponse,
    pub failure: Option<String>,
    pub cleanup_pending: usize,
}

/// Explicit compatibility path. It assumes the namespace/embedding operator
/// already isolates the reviewer endpoint; it does not inspect peer credentials.
pub fn run<F>(config: Config, document: &[u8], resume: bool, time: F) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_peers(config, document, resume, None, time)
}

/// resume permits only exact retrieval/reconciliation of a PREEXISTING request.
/// It never reads the evidence file, launches helpers, obtains a new human key,
/// recreates an old job, or retries the original effect. A peer profile is for
/// creation only; query-only recovery never pretends it authenticated a new peer.
pub fn run_with_peers<F>(
    config: Config,
    document: &[u8],
    resume: bool,
    peers: Option<&PeerProfile>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_publication(config, document, resume, peers, None, time)
}

/// Explicit stronger mode over this SAME workflow. The native publication profile
/// is persisted before any actor proposal and never retried through the legacy
/// path. Recovery is still receipt-only and reads no original/current evidence.
pub fn run_with_publication<F>(
    mut config: Config,
    document: &[u8],
    resume: bool,
    peers: Option<&PeerProfile>,
    publication: Option<&PublicationProfile>,
    mut time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    if resume && peers.is_some() {
        return Err("query-only resume does not accept a reviewer peer profile".into());
    }
    if let Some(profile) = peers {
        profile.check_host(&config)?;
    }
    let command = decode_command(document).map_err(debug)?;
    let Command::Submit { request, proposal } = command else {
        return Err("expected an original submit document".into());
    };
    let start = time();
    let logical = if resume {
        plus(start, config.timing.runtime_ms)?
    } else {
        proposal
            .deadline
            .min(plus(start, config.timing.runtime_ms)?)
    };
    let deadline = Deadline {
        logical,
        started: Instant::now(),
        wall: Duration::from_millis(config.timing.runtime_ms),
    };
    deadline.check(start)?;
    let (mut host, reviewer) = if resume {
        let result = match publication {
            Some(profile) => profile.open(&config.store, config.profile.clone()),
            None => FileOversight::open(&config.store, config.profile.clone()),
        }
        .map_err(debug)?;
        // Opening already performs the original fence. No absent-key fallback
        // is allowed to mint a new request after that recovery.
        result.0.request_status(request).map_err(debug)?;
        result
    } else {
        let (mut host, reviewer) = match publication {
            Some(profile) => profile.create(&config.store, config.profile.clone()),
            None => FileOversight::create(&config.store, config.profile.clone()),
        }
        .map_err(debug)?;
        host.enable_recovery_reserve(host.revision(), RecoveryReserve::terminal())
            .map_err(debug)?;
        host.enable_file_source(host.revision(), config.source_policy)
            .map_err(debug)?;
        // Only a drill gets here with such a setting. Its judges are told what those of the
        // real service are told, because the person sees that too.
        if let Some(rule) = config.judges_remember {
            host.enable_judge_memory(host.revision(), rule)
                .map_err(debug)?;
        }
        (host, reviewer)
    };
    if host.publication_validation_profile().map_err(debug)?
        != publication.map(|profile| profile.limits)
    {
        return Err("stored witness profile requires its matching explicit checked mode".into());
    }
    if host.file_source_status().map(|s| s.policy) != Some(config.source_policy)
        || host.journal_capacity().map_err(debug)?.reserve() != Some(RecoveryReserve::terminal())
        || !host.publication_guard_required()
        || config.profile.delivery.clock_domain != CLOCK_DOMAIN
    {
        return Err(
            "stored deployment does not match this mandatory source/recovery profile".into(),
        );
    }
    config.check_judges(&host)?;
    let admission = if resume {
        None
    } else {
        let observed = host
            .refresh_file_source(host.revision(), &mut config.source, time())
            .map_err(debug)?;
        host.observe_time(host.revision(), time()).map_err(debug)?;
        Some(observed.snapshot().clone())
    };
    let (port, mut driver) = host.into_supervised_driver();
    let mut wire = ActorWire::new(port);
    if let Some(snapshot) = admission {
        let revision = driver.supervisor().host().map_err(debug)?.revision();
        driver
            .supervisor_mut()
            .set_snapshot(revision, Some(snapshot))
            .map_err(debug)?;
    }
    let submitted = wire.exchange(document);
    if submitted.result.is_err() {
        return Ok(RunResult {
            response: submitted,
            failure: Some("original actor gateway refused submission".into()),
            cleanup_pending: 0,
        });
    }
    let work = if resume {
        resume_existing(&mut driver, request, &mut time)
    } else {
        execute(
            &mut driver,
            &reviewer,
            &mut config,
            request,
            &deadline,
            (peers, publication),
            &mut time,
        )
    };
    let failure = match work {
        Ok(()) => None,
        Err(error) => Some(stop_and_explain(&mut driver, request, &mut time, error)),
    };
    let response = wire.exchange(&encode_command(&Command::Poll { request }).map_err(debug)?);
    let cleanup_pending = cleanup(driver, config.timing.cleanup_ms, config.timing.poll_ms);
    Ok(RunResult {
        response,
        failure,
        cleanup_pending,
    })
}

fn resume_existing<F>(
    driver: &mut FileSupervisedDriver,
    request: u64,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let status = driver
        .supervisor()
        .host()
        .map_err(debug)?
        .request_status(request)
        .map_err(debug)?;
    if matches!(
        status.disposition,
        FileRequestDisposition::Admitted {
            stage: ActionState::Dispatching | ActionState::Unknown,
            ..
        }
    ) {
        driver.resume_reconciliation(request).map_err(debug)?;
        // The provider is unreachable on the original query-only path. Do not
        // substitute new context for historical outcome evidence.
        driver
            .step_with_evidence(time, |_, _| Err(fa_reference::Error::Incomplete), None)
            .map_err(debug)?;
    }
    Ok(())
}

fn execute<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    request: u64,
    deadline: &Deadline,
    profiles: (Option<&PeerProfile>, Option<&PublicationProfile>),
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let mut no_ingress = |_: &mut FileSupervisedDriver| Ok(false);
    execute_serviced(
        driver,
        reviewer,
        config,
        request,
        deadline,
        ExecuteServices {
            withdraw: None,
            peers: profiles.0,
            publication: profiles.1,
            ingress: &mut no_ingress,
            stop: None,
        },
        time,
    )
}

type Ingress<'a> = dyn FnMut(&mut FileSupervisedDriver) -> Result<bool, String> + 'a;
struct ExecuteServices<'a> {
    peers: Option<&'a PeerProfile>,
    publication: Option<&'a PublicationProfile>,
    ingress: &'a mut Ingress<'a>,
    /// Asked once when the judges have approved. True: it has taken the request
    /// back, so nobody else is asked and nothing is carried out.
    withdraw: Option<&'a mut Ingress<'a>>,
    // A live service transfers its original pre-intake listener, not a fresh quota.
    stop: Option<control::Control>,
}
struct LiveControl<'a> {
    stop: control::Control,
    ingress: &'a mut Ingress<'a>,
}
impl LiveControl<'_> {
    fn checkpoint<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        // Independent operator stop takes priority. Actor I/O never receives the
        // reviewer role and can only use the original restricted request port.
        if self.stop.checkpoint(driver, reviewer, deadline, time)? {
            return Ok(true);
        }
        // The ingress callback may have serviced the separately granted native
        // Fence. Even a terminal actor result or transport error must retire the
        // original driver before any following source/helper operation.
        let ingress = (self.ingress)(driver);
        let native = self.stop.native_stop(driver, time);
        match (ingress, native) {
            (Err(error), Err(stopping)) => {
                Err(format!("{error}; native fence cleanup: {stopping}"))
            }
            (Err(error), _) | (_, Err(error)) => Err(error),
            (Ok(terminal), Ok(stopped)) => Ok(terminal || stopped),
        }
    }
}

/// How often the judges look at one request. Every further look needs a world that has
/// changed or was out of sight since the last one, and it starts from nothing.
const LOOKS: u32 = 4;

/// Whether the program that writes the evidence has been silent for too long at this
/// moment. Only this kind of loss can be waited for: somebody is expected to write again.
/// Reads the file and nothing else, so a long wait leaves nothing in the history.
fn still_silent(config: &mut Config) -> bool {
    config.source.max_silence().is_some()
        && matches!(config.source.read(), Err(EvidenceError::Silent))
}

/// Whether the last reading failed because the writer has been silent for too long.
fn fell_silent(config: &Config) -> bool {
    config.source.status().failure == Some(EvidenceError::Silent)
}

/// Whether the last reading found a newer picture of the world than the judged one, or
/// none because its writer is silent. Evidence that is missing or wrong is neither.
fn no_longer_holds(config: &Config, judged: EvidenceIdentity) -> bool {
    let present = config.source.current();
    present.is_some_and(|present| present.identity() != judged) || fell_silent(config)
}

/// After an error at a review that the judges had finished. True: the world has changed
/// or is out of sight since they looked. The old review has been let go of, and they may
/// look again. False: that happened at the very moment of the release, and the request has
/// been cancelled. Any other error stays an error.
fn outdated(
    driver: &mut FileSupervisedDriver,
    config: &Config,
    request: u64,
    judged: EvidenceIdentity,
    error: String,
) -> Result<bool, String> {
    if !no_longer_holds(config, judged) {
        return Err(error);
    }
    if driver.release_outdated_review(request).is_ok() {
        return Ok(true);
    }
    let status = driver
        .supervisor()
        .host()
        .map_err(debug)?
        .request_status(request)
        .map_err(debug)?;
    let reserved = matches!(
        status.disposition,
        FileRequestDisposition::Admitted {
            stage: ActionState::Authorized,
            ..
        }
    );
    if reserved && driver.cancel_active().is_ok() {
        return Ok(false);
    }
    Err(error)
}

/// Carry out one request of a service. The AI gives every request its own time. If that is
/// over before anything of the request went out, only the request is over: it is cancelled,
/// and the `run` may go on. Whatever failed after that time counts as its consequence,
/// because nothing about the request holds any more. The next one passes every check anew.
fn execute_in_run<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    request: u64,
    run: &Deadline,
    services: ExecuteServices<'_>,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let expires = driver
        .supervisor()
        .host()
        .map_err(debug)?
        .request_action(request)
        .map_err(debug)?
        .spec()
        .deadline;
    let active = run.until(expires);
    let result = execute_serviced(driver, reviewer, config, request, &active, services, time);
    let Err(error) = result else {
        return Ok(());
    };
    let now = time();
    if now < expires || run.check(now).is_err() || !cancelled_unspent(driver, request) {
        return Err(error);
    }
    eprintln!("Request {request}: the time it was given is over, so it is cancelled ({error})");
    Ok(())
}

/// Cancel a request of which nothing has gone out. True only if the history then says so.
fn cancelled_unspent(driver: &mut FileSupervisedDriver, request: u64) -> bool {
    let stage = |driver: &FileSupervisedDriver| {
        let status = driver.supervisor().host().ok()?.request_status(request);
        match status.ok()?.disposition {
            FileRequestDisposition::Admitted { stage, .. } => Some(stage),
            FileRequestDisposition::NotAdmitted(_) => None,
        }
    };
    if !matches!(
        stage(driver),
        Some(
            ActionState::Proposed
                | ActionState::Prepared
                | ActionState::Reviewing
                | ActionState::Authorized
        )
    ) {
        return false;
    }
    // The first also ends judges that are still at work. Without any there is nothing to
    // end, and the second does it.
    let _ = driver.cancel_active();
    let _ = cancel_unspent(driver, request);
    stage(driver) == Some(ActionState::Cancelled)
}

fn execute_serviced<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    request: u64,
    deadline: &Deadline,
    services: ExecuteServices<'_>,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let ExecuteServices {
        peers,
        publication,
        ingress,
        mut withdraw,
        stop,
    } = services;
    let status = driver
        .supervisor()
        .host()
        .map_err(debug)?
        .request_status(request)
        .map_err(debug)?;
    let FileRequestDisposition::Admitted {
        attempt,
        stage: ActionState::Reviewing,
    } = status.disposition
    else {
        return Ok(()); // The ORIGINAL gateway/ledger supplies denied/nonadmitted outcomes.
    };
    // A separate stop-only endpoint is available before original capture or helper
    // launch. Exact retries never enter execute and cannot create this service.
    // Keep the same socket identity and admission history across live intake.
    // Non-service callers still create the original listener at this boundary.
    let stop = match stop {
        Some(stop) => stop,
        None => control::Control::new(config, request, peers)?,
    };
    let mut control = LiveControl { stop, ingress };
    if control.checkpoint(driver, reviewer, deadline, time)? {
        return Ok(());
    }
    let mut publication = match publication {
        Some(profile) => {
            // Freeze the original recipe and actual producer image BEFORE any
            // helper answer. The prepared value retains readers, not evidence.
            let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
            Some(profile.prepare_with_clock(&mut host, attempt, &mut *time)?)
        }
        None => None,
    };
    let programs = std::mem::take(&mut config.programs);
    let held_review = held_review::Continuation::new(driver, request, attempt, &programs)?;
    let mut reviews = None;
    let mut looks = 0;
    'look: loop {
        looks += 1;
        let mut waited = looks > 1;
        let mut told = false;
        let window = loop {
            let now = time();
            deadline.check(now)?;
            let window = ReviewWindow {
                commit_by: plus(now, config.timing.commit_ms)?,
                reveal_by: plus(now, config.timing.reveal_ms)?,
            };
            let too_late = window.reveal_by >= deadline.logical;
            if too_late || looks > LOOKS {
                let why = if too_late {
                    "the time left is too short for a review"
                } else {
                    "no picture of the world lasted long enough to judge it"
                };
                eprintln!("Request {request}: {why}, so it is cancelled");
                return cancel_unspent(driver, request);
            }
            if waited {
                if control.checkpoint(driver, reviewer, deadline, time)? {
                    return Ok(());
                }
                driver.reap_helpers();
            }
            let silent = still_silent(config);
            if !silent && (looks == 1 || driver.helpers_reaped()) {
                break window;
            }
            if silent && !told {
                eprintln!(
                    "Request {request}: the program that writes the evidence is silent. Nothing is judged or sent until it writes again"
                );
                told = true;
            }
            waited = true;
            pause(config.timing.poll_ms);
        };
        if looks > 1 {
            eprintln!(
                "Request {request}: the world has changed or was out of sight since the judges looked, so they look again"
            );
        }
        let input_revision = driver
            .supervisor()
            .host()
            .map_err(debug)?
            .input_revision(attempt)
            .map_err(debug)?;
        // Successor rounds may use keys that a later scheduled request would have
        // preferred. Allocation observes the original bounded round history; it
        // does not open a round or replenish any selected allowance.
        let round = driver
            .supervisor()
            .next_review_round(request)
            .map_err(debug)?;
        let launch = FileReviewLaunch {
            request,
            round,
            window,
            expected_input_revision: input_revision,
            workers: programs.clone(),
            limits: HelperLimits::default(),
        };
        if control.checkpoint(driver, reviewer, deadline, time)? {
            return Ok(());
        }
        let started = driver.start_file_process_review(&mut config.source, launch, &mut *time);
        let mut judged = match started {
            Ok(judged) => judged,
            // The limit passed between the check above and this reading.
            Err(_) if fell_silent(config) => continue 'look,
            Err(error) => return Err(debug(error)),
        };
        loop {
            deadline.check(time())?;
            if control.checkpoint(driver, reviewer, deadline, time)? {
                return Ok(());
            }
            let report = driver.step_from_file(&mut config.source, &mut *time, None);
            let event = report.result.map_err(debug)?;
            match event {
                FileDriverEvent::Workers { .. } => pause(config.timing.poll_ms),
                FileDriverEvent::ReviewApplied { .. }
                    if matches!(driver.phase(), FileDriverPhase::AwaitingDispatch { .. }) =>
                {
                    break;
                }
                FileDriverEvent::ReviewApplied { receipt, .. }
                    if receipt.policy.control.decision.consequence == Consequence::HoldEffect =>
                {
                    if let Some(held_review) = &held_review {
                        if held_review.wait(
                            driver,
                            reviewer,
                            config,
                            deadline,
                            &mut control,
                            time,
                        )? {
                            // The operator's further round has read the evidence again.
                            if let Some(present) = config.source.current() {
                                judged = present.identity();
                            }
                            continue;
                        }
                    }
                    cancel_unspent(driver, request)?;
                    return Ok(());
                }
                // They would have let it through, but the world is no longer the one they
                // judged, or nobody has seen it for too long. A "no" needs no evidence. It
                // has been applied by now and never gets here.
                FileDriverEvent::ReviewRejected { error, .. }
                    if (error == fa_reference::Error::Stale && no_longer_holds(config, judged))
                        || (error == fa_reference::Error::Incomplete && fell_silent(config)) =>
                {
                    continue 'look;
                }
                FileDriverEvent::ReviewApplied { .. }
                | FileDriverEvent::ReviewRejected { .. }
                | FileDriverEvent::Stopped { .. } => {
                    cancel_unspent(driver, request)?;
                    return Ok(());
                }
                FileDriverEvent::WorkersFailed { failure, .. } => return Err(debug(failure)),
                _ => {
                    return Err(format!(
                        "unexpected original driver review event: {event:?}"
                    ));
                }
            }
        }
        if control.checkpoint(driver, reviewer, deadline, time)? {
            return Ok(());
        }
        // Only here does taking a request back look to the actor like a refusal by the
        // judges: they are done, the person was not asked, and nothing was carried out.
        // Asked at the first look only, or more looks would mean more chances of it.
        if let Some(withdraw) = withdraw.take()
            && withdraw(driver)?
        {
            return Ok(());
        }
        // One endpoint and one allowance of connections, however often the judges look.
        if reviews.is_none() {
            reviews = Some(review_session::Session::new(config, request, peers)?);
        }
        let reviews = reviews.as_mut().expect("opened above");
        let mut approval =
            match reviews.review(driver, reviewer, config, deadline, &mut control, time) {
                Ok(approval) => approval,
                Err(error) => {
                    if outdated(driver, config, request, judged, error)? {
                        continue 'look;
                    }
                    return Ok(());
                }
            };
        if approval.is_none() {
            cancel_unspent(driver, request)?;
            return Ok(());
        }
        let mut released = Ok(true);
        loop {
            deadline.check(time())?;
            if control.checkpoint(driver, reviewer, deadline, time)? {
                return Ok(());
            }
            if reviews.continue_after_narrowing(driver)? {
                // Retire the withdrawn human key before accepting a new independent
                // decision. The original listener, candidate allowance and deadline
                // remain owned by this same reviewer session.
                drop(approval.take());
                approval =
                    match reviews.review(driver, reviewer, config, deadline, &mut control, time) {
                        Ok(approval) => approval,
                        Err(error) => {
                            if outdated(driver, config, request, judged, error)? {
                                continue 'look;
                            }
                            return Ok(());
                        }
                    };
                if approval.is_none() {
                    cancel_unspent(driver, request)?;
                    return Ok(());
                }
                continue;
            }
            let stepped = match &mut publication {
                Some(profile) => {
                    profile.step_or_wait(driver, &mut config.source, time, approval.as_ref())
                }
                None => driver
                    .step_from_file(&mut config.source, &mut *time, approval.as_ref())
                    .result
                    .map(Some)
                    .map_err(debug),
            };
            let event = match stepped {
                Ok(event) => event,
                Err(error) => {
                    if outdated(driver, config, request, judged, error)? {
                        continue 'look;
                    }
                    return Ok(());
                }
            };
            let Some(event) = event else {
                // Retry only acknowledged producer lag. Yield to the SAME deadline
                // and independent stop checkpoint above before acquiring again.
                pause(config.timing.poll_ms);
                continue;
            };
            match event {
                FileDriverEvent::Dispatched { .. } => {}
                FileDriverEvent::PublicationChecked {
                    publication,
                    source_failure,
                    ..
                } => {
                    released = check_release(driver, request, publication);
                    if let (Ok(false), Some(failure)) = (&released, source_failure) {
                        eprintln!("Its evidence could not be read: {failure:?}");
                    }
                }
                FileDriverEvent::PublicationUnknown { error, .. } => return Err(debug(error)),
                // The endpoint's receipt is recorded first, whatever it says.
                FileDriverEvent::Reconciled { .. } => return released.map(|_| ()),
                FileDriverEvent::Stopped { .. } => return Ok(()),
                _ => {
                    return Err(format!(
                        "unexpected original driver publication event: {event:?}"
                    ));
                }
            }
        }
    }
}

/// Whether an approved request really went out; if not, the reason is said. A
/// wiring check that fails after both approvals is an alarm about the deployment
/// and not an ordinary refusal, so it is an error and ends the run.
fn check_release(
    driver: &FileSupervisedDriver,
    request: u64,
    publication: CheckedPublication,
) -> Result<bool, String> {
    if matches!(publication.outcome, EndpointOutcome::Executed { .. }) {
        return Ok(true);
    }
    let last = driver
        .topology()
        .and_then(|topology| topology.last_observation())
        .filter(|last| last.request == Some(request));
    if let Some(DriverTopologyOutcome::Finished(Ok(report))) = last.map(|last| &last.outcome)
        && let Some(refusal) = &report.refusal
    {
        return Err(format!(
            "request {request} was approved but not released: the last wiring check failed: \
             {refusal:?}"
        ));
    }
    eprintln!(
        "Request {request} was approved but not released: {:?}",
        publication.basis
    );
    Ok(false)
}

fn cancel_unspent(driver: &mut FileSupervisedDriver, request: u64) -> Result<(), String> {
    let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
    let status = host.request_status(request).map_err(debug)?;
    if matches!(
        status.disposition,
        FileRequestDisposition::Admitted {
            stage: ActionState::Proposed
                | ActionState::Prepared
                | ActionState::Reviewing
                | ActionState::Authorized,
            ..
        }
    ) {
        let revision = host.revision();
        host.cancel_request(revision, request).map_err(debug)?;
    }
    Ok(())
}
fn stop<F>(driver: &mut FileSupervisedDriver, operation: u64, time: &mut F) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let request = {
        let host = driver.supervisor().host().map_err(debug)?;
        let state = host.inspect();
        match state.stop {
            Some(receipt) => receipt.request(),
            None => StopRequest {
                operation,
                expected_control_sequence: state.control.sequence,
                expected_authority_epoch: state.control.ledger.epoch,
            },
        }
    };
    let result = driver
        .stop_with_recovery_reserve(request, time)
        .map_err(debug)?;
    result.drain.map_err(debug)?;
    Ok(())
}
/// End failed work with the original Stop and return the whole reason. The stop
/// comes BEFORE its fallible drain, so both facts survive if the stop is durable
/// and the settlement is not. This never erases a storage fault and never refunds
/// an unknown external outcome. A run whose journal is used up also says so here,
/// because its first error is only a bare `Limit`.
fn stop_and_explain<F>(
    driver: &mut FileSupervisedDriver,
    operation: u64,
    time: &mut F,
    error: String,
) -> String
where
    F: FnMut() -> ElapsedTick,
{
    // Read before stopping. The stop itself spends the space kept for it.
    let error = match journal_shortage(driver) {
        Some(shortage) => format!("{error}; {shortage}"),
        None => error,
    };
    match stop(driver, operation, time) {
        Ok(()) => error,
        Err(stopping) => format!("{error}; stop/drain: {stopping}"),
    }
}
/// One step can record several events together, so a journal with a few events
/// left may already refuse work. This reports measured space, not a cause.
fn journal_shortage(driver: &FileSupervisedDriver) -> Option<String> {
    let space = driver.supervisor().host().ok()?.journal_capacity().ok()?;
    let (limits, used, left) = (space.limits(), space.used(), space.ordinary_remaining());
    if left.events >= 8 && left.bytes >= limits.bytes / 64 {
        return None;
    }
    Some(format!(
        "this run's journal has little or no room for more work: it holds {} of {} events \
         and {} of {} bytes, and keeps {} events for stopping",
        used.events,
        limits.events,
        used.bytes,
        limits.bytes,
        space.reserve().map_or(0, |reserve| reserve.events),
    ))
}
fn cleanup(driver: FileSupervisedDriver, limit_ms: u64, poll_ms: u64) -> usize {
    let mut released = driver.release();
    let start = Instant::now();
    if let Some(children) = &mut released.children {
        children.request_stop_all();
        while !children.all_reaped() && start.elapsed() < Duration::from_millis(limit_ms) {
            children.reap();
            pause(poll_ms);
        }
        let remaining = children
            .statuses()
            .values()
            .filter(|status| status.exit.is_none())
            .count();
        if remaining != 0 {
            eprintln!("Direct children not confirmed reaped at shutdown: {remaining}");
        }
        remaining
    } else {
        0
    }
}
pub(crate) fn nonce() -> Result<[u8; 32], String> {
    let mut bytes = [0; 32];
    File::open("/dev/urandom")
        .map_err(debug)?
        .read_exact(&mut bytes)
        .map_err(debug)?;
    if bytes == [0; 32] {
        return Err("invalid zero review session".into());
    }
    Ok(bytes)
}
