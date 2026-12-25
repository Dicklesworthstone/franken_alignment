//! Delayed independent labels on an exact original recorded native request.
//! No actor intake, human review, source refresh, helper, resume or effect retry.
use super::super::super::evaluator;
use super::super::{
    Control, Deadline, Duration, ElapsedTick, FileOversight, FileSupervisedDriver, Instant,
    RecoveryReserve, bootstrap, check_profiles, finish, pause, plus, topology,
};
use super::{
    Config, Inputs, PeerProfile, Profile, PublicationProfile, Selection, anchors, debug, recovery,
};

use fa_reference::action::consequence::delivery::persistent::observed::guarded::anchored::FileHistoryAnchor;

// Capture from the same acknowledged host before gateway transfer or final
// retirement. A failed destination cannot prevent the other archive attempt.
enum Archives<'a, 'b> {
    History(
        &'a anchors::Selection,
        Result<Option<FileHistoryAnchor>, String>,
    ),
    Paired(&'a topology::Custody<'b>, topology::Captured),
}

impl<'a, 'b> Archives<'a, 'b> {
    fn capture(
        host: &FileOversight,
        history: &'a anchors::Selection,
        topology: Option<&'a topology::Custody<'b>>,
    ) -> Self {
        match topology {
            Some(source) => Self::Paired(source, source.capture_evaluation(host)),
            None => Self::History(history, history.capture(host)),
        }
    }

    fn check(&self) -> Result<(), String> {
        match self {
            Self::History(_, captured) => captured.as_ref().map(|_| ()).map_err(Clone::clone),
            Self::Paired(_, captured) => captured.check(),
        }
    }

    fn finish(self, outcome: Result<(), String>) -> Result<(), String> {
        match self {
            Self::History(history, captured) => history.finish_capture(captured, outcome),
            Self::Paired(source, captured) => source.finish_capture(captured, outcome),
        }
    }
}

impl Selection {
    /// Reopen an independently anchored history only for case discovery and
    /// assessment. The same Stop transport covers every replay event and the
    /// complete finite evaluator lifetime. A missing or different recorded
    /// request refuses before the original cursor can acknowledge its Fence.
    pub(in super::super) fn serve_history<F>(
        &self,
        config: Config,
        peers: (&Profile, &PeerProfile),
        inputs: Inputs,
        publication: Option<&PublicationProfile>,
        history: &anchors::Selection,
        topology: Option<&topology::Selection>,
        finishing: Option<u64>,
        mut time: F,
    ) -> Result<(), String>
    where
        F: FnMut() -> ElapsedTick,
    {
        if !self.evaluate_only {
            return Err(super::USAGE.into());
        }
        let (actor, reviewer_profile) = peers;
        if let Some(previous) = finishing {
            finish::Intent::Finish(previous).check(true, actor.request)?;
        }
        check_profiles(&config, actor, reviewer_profile)?;
        history.check(&config, &[(actor, None)], reviewer_profile, None, true)?;
        self.check(
            &config,
            actor,
            reviewer_profile,
            (None, None, Some(history)),
            (true, publication, None),
        )?;
        if inputs.decoder.profile().identity().tenant != config.profile.delivery.scope.tenant {
            return Err("native model tenant mismatch".into());
        }
        let selected = bootstrap::selection(&config, &inputs, publication)?;
        let mut custody = if let Some(source) = topology {
            publication
                .map(PublicationProfile::check_native_evaluation)
                .transpose()?;
            source.check_mode(true)?;
            source.check(&config, actor, reviewer_profile, Some(history))?;
            source.check_evaluation(self)?;
            Some(topology::Custody::admit(&config, source, Some(history))?)
        } else {
            None
        };
        let plain = if custody.is_none() {
            // This independent document supplies the current policy, original
            // campaign guard and its floors. It selects no live governor service.
            // The evaluation document and profile keep their own stricter floors.
            let governed = self
                .policy_requirements
                .as_ref()
                .map(|requirements| requirements.requirements(&config, &inputs));
            let expected = self
                .recovery
                .as_ref()
                .ok_or(super::USAGE)?
                .expected_with_inventory(
                    &self.settings,
                    &config,
                    &inputs,
                    &selected,
                    governed.as_ref(),
                )?;
            let anchor = history.input().ok_or(super::USAGE)?;
            Some((expected, anchor))
        } else {
            None
        };
        let runtime = actor.runtime_ms.min(config.timing.runtime_ms);
        let start = time();
        let deadline = Deadline {
            logical: plus(start, runtime)?,
            started: Instant::now(),
            wall: Duration::from_millis(runtime),
        };
        // The actor and review endpoints are never bound. This listener admits
        // only the existing independent Stop protocol, including during replay.
        let mut control = Control::new(&config, actor.request, Some(reviewer_profile))?;
        let (host, reviewer, evaluator) = if let Some(source) = &mut custody {
            let (host, reviewer, evaluator) = source.recover(
                &config,
                &inputs,
                selected,
                Some(self),
                Some((actor.request, finishing)),
                &mut control,
                &deadline,
                &mut time,
            )?;
            let Some(evaluator) = evaluator else {
                return source.finish_capture(
                    source.capture_evaluation(&host),
                    Err("original historical recovery supplied no evaluator".into()),
                );
            };
            (host, reviewer, evaluator)
        } else {
            let (expected, anchor) = plain.expect("ordinary native recovery was preflighted");
            let (recovery, pending) = recovery::ready(
                &config,
                &inputs,
                selected,
                &expected,
                &self.settings.protocol,
                anchor,
                &mut control,
                &deadline,
                &mut time,
            )?;
            if pending {
                let target = recovery
                    .into_recovery_stop(control.recovery_operation()?)
                    .map_err(debug)?;
                return Err(control.stop_recovery_with_history(
                    target,
                    Some(history),
                    &deadline,
                    &mut time,
                )?);
            }
            // These are immutable original-history selectors, after full guarded
            // Ready verification. They cannot create a missing Message or Finish,
            // reconcile an uncertain effect, or demand a newer numerical cursor.
            match finishing {
                Some(previous) => recovery.recorded_finish(
                    previous,
                    actor.request,
                    inputs.generation,
                    &inputs.request,
                ),
                None => {
                    recovery.recorded_message(actor.request, inputs.generation, &inputs.request)
                }
            }
            .map_err(debug)?;
            deadline.check(time())?;
            if control.recovery_pending_peer()? {
                let target = recovery
                    .into_recovery_stop(control.recovery_operation()?)
                    .map_err(debug)?;
                return Err(control.stop_recovery_with_history(
                    target,
                    Some(history),
                    &deadline,
                    &mut time,
                )?);
            }
            let (host, roles) = recovery.finish().map_err(debug)?;
            // Guarded recovery reissues the original complete role inventory. This
            // service retains only Stop and evaluator custody, never policy consent.
            drop(roles.oversight.policy_governor);
            (host, roles.oversight.human, roles.evaluator)
        };
        let checked: Result<(), String> = (|| {
            if !host.generated_text_stream_required().map_err(debug)?
                || !host.publication_guard_required()
                || host.file_source_status().map(|status| status.policy)
                    != Some(config.source_policy)
                || host.journal_capacity().map_err(debug)?.reserve()
                    != Some(RecoveryReserve::terminal())
                || host.publication_validation_profile().map_err(debug)?
                    != publication.map(|profile| profile.limits)
            {
                return Err(
                    "historical native source, reserve and publication contracts must match".into(),
                );
            }
            Ok(())
        })();
        if let Err(error) = checked {
            return Archives::capture(&host, history, custody.as_ref()).finish(Err(error));
        }
        // Gateway transfer adds no journal event. Retain this exact successor
        // even if transfer fails; no actor port escapes the evaluation service.
        let captured = Archives::capture(&host, history, custody.as_ref());
        if let Err(error) = captured.check() {
            return captured.finish(Err(error));
        }
        let (port, supervisor) = match host.into_generated_text_actor_gateway() {
            Ok(gateway) => gateway,
            Err(error) => return captured.finish(Err(debug(error))),
        };
        drop(port);
        drop(captured);
        let mut driver = FileSupervisedDriver::new(supervisor);
        let outcome: Result<(), String> = (|| {
            deadline.check(time())?;
            if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                return Ok(());
            }
            let service =
                evaluator::Service::start(&self.peer, actor, evaluator, &driver, &deadline)?;
            control.install_evaluator(Some(service));
            while control.has_live_evaluator() && deadline.check(time()).is_ok() {
                if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                    break;
                }
                if control.has_live_evaluator() {
                    pause(actor.poll_ms.clamp(1, 50));
                }
            }
            Ok(())
        })();
        // Even an error or partial request cannot mutate the retained cut after
        // this point. Explicit Stop outcomes and unknown charges remain original.
        control.finish_evaluator();
        if let Some(mut service) = control.take_evaluator() {
            service.retire();
        }
        drop(control);
        match driver.supervisor().host() {
            Ok(host) => Archives::capture(&host, history, custody.as_ref()).finish(outcome),
            Err(error) => {
                crate::workflow::continuation::checkpoint::combine(outcome, Err(debug(error)))
            }
        }
    }
}
