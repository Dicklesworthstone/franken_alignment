//! One bounded reviewer endpoint across original authority restrictions.
//! A retained helper result may survive NarrowAuthority; its old human key never
//! does. Reapproval needs a fresh authenticated connection, nonce and explicit
//! decision, under the SAME listener, candidate allowance and workflow deadline.
//!
//! A person may lose the connection, or answer too late. Neither says anything about the
//! action and neither is a failure of the service, so neither ends the run.

use super::{
    Admission, BoundSocket, Config, Deadline, Duration, ElapsedTick, FileHumanPermit,
    FileHumanReviewer, FileOversight, FileSupervisedDriver, Instant, LiveControl, PeerProfile,
    ReviewDecision, ReviewerPhase, ReviewerProgress, debug, io, nonce, pause, plus,
};
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::ReviewerError;

pub(super) struct Session {
    socket: BoundSocket,
    admission: Admission,
    request: u64,
}

impl Session {
    pub(super) fn new(
        config: &Config,
        request: u64,
        peers: Option<&PeerProfile>,
    ) -> Result<Self, String> {
        let path = peers.map_or_else(|| config.socket(request), |profile| profile.socket(request));
        let admission = Admission::new(peers)?;
        if let Some(profile) = peers {
            profile.check_directory()?;
        }
        let socket = BoundSocket::bind(&path, peers.map(PeerProfile::owner))?;
        if peers.is_none() {
            eprintln!(
                "Reviewer peer credentials are unchecked: legacy namespace-isolated transport"
            );
        }
        eprintln!("Independent reviewer endpoint ready: {path:?}");
        Ok(Self {
            socket,
            admission,
            request,
        })
    }

    /// Discover and explicitly consume only the native acknowledged narrowing
    /// chain for this original Ready job. There is no generic stale refresh and
    /// no reviewer, source, clock, helper, permit or journal work in this step.
    pub(super) fn continue_after_narrowing(
        &self,
        driver: &mut FileSupervisedDriver,
    ) -> Result<bool, String> {
        let Some(operation) = driver
            .pending_narrowing_continuation(self.request)
            .map_err(debug)?
        else {
            return Ok(false);
        };
        driver
            .continue_after_narrowing(self.request, operation)
            .map_err(debug)?;
        Ok(true)
    }

    pub(super) fn review<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        reviewer: &FileHumanReviewer,
        config: &mut Config,
        deadline: &Deadline,
        control: &mut LiveControl<'_>,
        time: &mut F,
    ) -> Result<Option<FileHumanPermit>, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        // The question that was asked and has no answer yet: its ID, and until when it
        // can be answered with a yes. It outlives the connection over which it was asked.
        let mut asked: Option<(u64, ElapsedTick)> = None;
        'offer: loop {
            // An earlier connection of this session broke, or belonged to an offer
            // that a restriction withdrew. It has been dropped by now.
            self.admission.reopen();
            let stream = loop {
                deadline.check(time())?;
                if asked.is_some_and(|(_, expires)| time() >= expires) {
                    eprintln!(
                        "Request {}: the reviewer has gone, and the time to approve it is over, so it is cancelled",
                        self.request
                    );
                    return Ok(None);
                }
                if control.checkpoint(driver, reviewer, deadline, time)? {
                    return Ok(None);
                }
                if self.continue_after_narrowing(driver)? {
                    asked = None;
                }
                match self.socket.listener.accept() {
                    Ok((stream, _)) => match self.admission.admit(stream)? {
                        Some(stream) => break stream,
                        None => pause(config.timing.poll_ms),
                    },
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) =>
                    {
                        pause(config.timing.poll_ms)
                    }
                    Err(error) => return Err(debug(error)),
                }
            };
            // Authentication still precedes every source capture and new human
            // request. Rejected candidates cannot spend that work. An accepted
            // socket with no offer has no stale decision to reuse.
            if control.checkpoint(driver, reviewer, deadline, time)? {
                return Ok(None);
            }
            if self.continue_after_narrowing(driver)? {
                asked = None;
            }
            let (key, expires) = match asked {
                // The same question with the same expiry, and nothing new in the history.
                Some(question) => question,
                None => self.ask(driver, config, deadline, time)?,
            };
            asked = Some((key, expires));
            let mut connection = {
                let host = driver.supervisor().host().map_err(debug)?;
                let request = host.human_request(key).map_err(debug)?;
                stream.into_connection(&host, reviewer, request, nonce()?)?
            };
            let application = loop {
                deadline.check(time())?;
                if control.checkpoint(driver, reviewer, deadline, time)? {
                    return Ok(None);
                }
                if self.continue_after_narrowing(driver)? {
                    // The native restriction withdrew this pending/approved
                    // request. A decision buffered on this old connection must
                    // never be applied to the new predecessor.
                    drop(connection);
                    asked = None;
                    continue 'offer;
                }
                let step = {
                    let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
                    connection.step(&mut host, reviewer, &mut *time)
                };
                let progress = match step {
                    Ok(progress) => progress,
                    // An answer counts only when it has arrived completely. None has, so
                    // the question stays open, and the same person may connect again.
                    Err(ReviewerError::Io(kind)) if connection.committed().is_none() => {
                        eprintln!(
                            "Request {}: the reviewer's connection ended before an answer ({kind:?})",
                            self.request
                        );
                        continue 'offer;
                    }
                    // A yes that came too late is not taken, and nobody can say yes any more.
                    Err(
                        ReviewerError::Protocol(Error::Stale)
                        | ReviewerError::Journal(JournalError::Contract(Error::Stale)),
                    ) if time() >= expires => {
                        eprintln!(
                            "Request {}: the approval came after its time was over, so it is cancelled",
                            self.request
                        );
                        return Ok(None);
                    }
                    Err(error) => return Err(debug(error)),
                };
                match progress {
                    ReviewerProgress::Applied(application) => break application,
                    ReviewerProgress::Complete => {
                        return Err("reviewer completed without an application".into());
                    }
                    ReviewerProgress::Progress | ReviewerProgress::Blocked => {
                        pause(config.timing.poll_ms)
                    }
                }
            };
            if application.receipt.decision != ReviewDecision::Approve
                && application.approval.is_some()
            {
                return Err("unexpected key for a restrictive reviewer decision".into());
            }

            // An already applied decision retains its historical receipt. Drain
            // that SAME receipt under the original bounded cleanup grace; a later
            // restriction cannot turn receipt loss into an unapplied decision.
            // If approval was withdrawn meanwhile, require a different request
            // and an independently initiated connection after the drain.
            let mut narrowed = false;
            let drain_started = Instant::now();
            while connection.phase() != ReviewerPhase::Complete
                && drain_started.elapsed() < Duration::from_millis(config.timing.cleanup_ms)
            {
                if control.checkpoint(driver, reviewer, deadline, time)? {
                    return Ok(None);
                }
                narrowed |= self.continue_after_narrowing(driver)?;
                let result = {
                    let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
                    connection.step(&mut host, reviewer, &mut *time)
                };
                match result {
                    Ok(ReviewerProgress::Complete) => break,
                    Ok(ReviewerProgress::Applied(_)) => {
                        return Err("duplicate reviewer application".into());
                    }
                    Ok(_) => pause(config.timing.poll_ms),
                    Err(error) => {
                        eprintln!("Committed review receipt was not delivered: {error:?}");
                        break;
                    }
                }
            }
            if narrowed {
                // A rejection/revocation is still terminal for this workflow;
                // narrowing cannot turn it into an invitation to approve again.
                if application.approval.is_none() {
                    return Ok(None);
                }
                drop(application.approval);
                drop(connection);
                asked = None;
                continue 'offer;
            }
            return Ok(application.approval);
        }
    }

    /// Put the question into the history. Returns its ID and until when a yes counts.
    fn ask<F>(
        &self,
        driver: &mut FileSupervisedDriver,
        config: &mut Config,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<(u64, ElapsedTick), String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let expires = plus(time(), config.profile.human.max_validity_ticks)?.min(deadline.logical);
        let (policy_only, key) = {
            let host = driver.supervisor().host().map_err(debug)?;
            (
                host.policy_only_file_source_required(),
                unused_request_key(&host, self.request, config.profile.human.max_requests)?,
            )
        };
        let source = &mut config.source;
        let report = if policy_only {
            driver.request_learned_human_approval_from_policy_file(source, key, expires, time)
        } else {
            driver.request_human_approval_from_file(source, key, expires, time)
        };
        let request = report.result.map_err(|error| match error {
            JournalError::Contract(Error::Limit) => format!(
                "the reviewer cannot be asked again: a limit is reached, and human.max_requests allows {} questions in one run",
                config.profile.human.max_requests
            ),
            error => debug(error),
        })?;
        Ok((request.evidence().id(), request.evidence().expires_at()))
    }
}

/// Human request identities and actor request identities share no semantics.
/// Preserve the preferred original ID when free, then inspect at most the
/// ORIGINAL finite request capacity plus one. This also avoids a renewal key
/// colliding with a later scheduled actor request. Opaque-ID wrap is explicit;
/// control sequences, epochs and counters never wrap or reset here.
fn unused_request_key(host: &FileOversight, preferred: u64, maximum: usize) -> Result<u64, String> {
    if preferred == 0 || maximum == 0 {
        return Err("human request selection requires nonzero identity and capacity".into());
    }
    let mut selected = preferred;
    for _ in 0..=maximum {
        match host.human_request(selected) {
            Err(JournalError::Contract(Error::Missing)) => return Ok(selected),
            Ok(_) => {}
            Err(error) => return Err(debug(error)),
        }
        selected = selected.checked_add(1).unwrap_or(1);
    }
    Err("original human request identity capacity is exhausted".into())
}
