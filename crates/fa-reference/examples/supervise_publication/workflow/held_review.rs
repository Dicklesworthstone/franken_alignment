//! Explicit successor rounds for one original ordinary or native generated request.
//! No actor poll, source change, old receipt or helper result requests a retry.

use super::{
    Config, Deadline, ElapsedTick, FileHumanReviewer, FileReviewLaunch, FileSupervisedDriver,
    HelperLimits, LiveControl, ReviewWindow, debug, pause, plus,
};
use crate::program::quote;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::driver::evidence::FileSourceReviewError;
use fa_reference::action::consequence::oversight::escalation::ReportFault;
use fa_reference::action::consequence::oversight::helper_processes::HelperProgram;
use std::collections::BTreeMap;

pub(super) struct Continuation {
    request: u64,
    attempt: u64,
    programs: BTreeMap<String, HelperProgram>,
}

impl Continuation {
    /// Freeze the host-selected recipe before the first worker starts. The
    /// original optional operator custodian determines whether Hold may wait;
    /// legacy callers retain their original cancellation behavior.
    pub(super) fn new(
        driver: &FileSupervisedDriver,
        request: u64,
        attempt: u64,
        programs: &BTreeMap<String, HelperProgram>,
    ) -> Result<Option<Self>, String> {
        Ok(driver
            .supervisor()
            .has_live_convening()
            .map_err(debug)?
            .then(|| Self {
                request,
                attempt,
                programs: programs.clone(),
            }))
    }

    /// If the next review needs a report, take it from the reasons that the judges
    /// sealed with their votes. If none of them can be used, the request stays held
    /// and the operator's plan says `report_missing`.
    fn report(&self, driver: &mut FileSupervisedDriver) -> Result<(), String> {
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        if !host.report_due(self.attempt) {
            return Ok(());
        }
        let revision = host.revision();
        let examined = match host.file_objection(revision, self.attempt) {
            Ok(examined) => examined,
            // The evidence has changed since the votes, so they are about other inputs.
            Err(JournalError::Contract(Error::Incomplete)) => {
                eprintln!(
                    "Request {}: no report, because the evidence has changed",
                    self.request
                );
                return Ok(());
            }
            Err(error) => return Err(debug(error)),
        };
        for (report, fault) in examined {
            let view: String = report.view.iter().map(|b| format!("{b:02x}")).collect();
            eprintln!(
                "Request {}: report by judge {} of generation {} about view {view}, with {} reasons, {} quotations and {} signatures: {}",
                self.request,
                quote(&report.reporter),
                report.generation,
                report.reasons.len(),
                report.quotations.len(),
                report.signatures.len(),
                fault.map_or("filed", ReportFault::code),
            );
        }
        Ok(())
    }

    /// Wait only within the original action/service lifetime. The original
    /// Stop path remains first; operator and actor ingress retain their same
    /// identities, quotas and listeners. Each consumed ticket can launch once.
    pub(super) fn wait<F>(
        &self,
        driver: &mut FileSupervisedDriver,
        reviewer: &FileHumanReviewer,
        config: &mut Config,
        deadline: &Deadline,
        control: &mut LiveControl<'_>,
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        self.report(driver)?;
        loop {
            deadline.check(time())?;
            if control.checkpoint(driver, reviewer, deadline, time)? {
                return Ok(false);
            }
            // Retiring the operator listener drops the original custodian and
            // revokes its unconsumed requests. No replacement grant is issued.
            if !driver.supervisor().has_live_convening().map_err(debug)? {
                return Ok(false);
            }
            driver.reap_helpers();
            if driver.helpers_reaped() {
                if let Some(ticket) = driver.take_pending_convene(self.request).map_err(debug)? {
                    if ticket.request() != self.request {
                        return Err("held-review handoff belongs to a different request".into());
                    }
                    let mut told = false;
                    while super::still_silent(config) {
                        if !told {
                            eprintln!(
                                "Request {}: the program that writes the evidence is silent. The review that the operator asked for waits until it writes again",
                                self.request
                            );
                            told = true;
                        }
                        deadline.check(time())?;
                        if control.checkpoint(driver, reviewer, deadline, time)? {
                            return Ok(false);
                        }
                        pause(config.timing.poll_ms);
                    }
                    let now = time();
                    deadline.check(now)?;
                    let window = ReviewWindow {
                        commit_by: plus(now, config.timing.commit_ms)?,
                        reveal_by: plus(now, config.timing.reveal_ms)?,
                    };
                    if window.reveal_by >= deadline.logical {
                        eprintln!(
                            "Request {}: the time left is too short for the review the operator asked for",
                            self.request
                        );
                        return Ok(false);
                    }
                    let launch = FileReviewLaunch {
                        request: self.request,
                        round: ticket.round(),
                        window,
                        expected_input_revision: ticket.expected().input_revision,
                        workers: self.programs.clone(),
                        limits: HelperLimits::default(),
                    };
                    // This native method validates the exact original held
                    // predecessor before any read, then captures the source
                    // afresh and opens an entirely new frozen round. Identical
                    // complete evidence is valid for an explicit bounded retry
                    // after helper recovery. A failure never retries itself.
                    let why = match driver.start_file_convened_process_review(
                        &mut config.source,
                        ticket,
                        launch,
                        &mut *time,
                    ) {
                        Ok(_) => return Ok(true),
                        // The limit passed between the check above and this reading.
                        Err(_) if super::fell_silent(config) => {
                            "the program that writes the evidence fell silent just then"
                        }
                        // For example an evaluator's label that came in the same turn.
                        Err(FileSourceReviewError::Control(JournalError::Contract(
                            Error::Stale,
                        ))) => "the history has changed since the operator asked",
                        Err(error) => return Err(debug(error)),
                    };
                    // No review has begun, and the request is held as before. The
                    // operator's order is used up, but they may give another one.
                    eprintln!(
                        "Request {}: the review that the operator asked for did not begin, because {why}",
                        self.request
                    );
                }
            }
            pause(config.timing.poll_ms);
        }
    }
}
