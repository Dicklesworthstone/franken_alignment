//! After a refused request, put the actor back to before it.
//!
//! The first founding essay compares stopping a model to sedation: it need not
//! remember the incident. The record does. Nothing that was carried out, charged
//! or counted goes back, and from then on the actor may only use the versions of
//! the target that the announced requests still need.
//!
//! This only commits the decision. The command runner reads it from the record
//! and restores what the actor worked on, and its mark is what makes `work`
//! forget. So there is one decision, and no half of it is used alone.
//!
//! If only a refusal ever put the actor back, an actor that notices it was put
//! back would know that it was caught. So the same can be done to a request that
//! the judges have just approved, at a moment that nobody can foresee.
use super::{
    ActionState, Config, Error, FileRequestDisposition, FileSupervisedDriver, JournalError, debug,
};
use fa_reference::action::consequence::delivery::persistent::observed::containment::{
    FileCheckpoint, FileResetRequest,
};
use fa_reference::action::consequence::delivery::persistent::{FileDeliverySnapshot, FileRewind};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::gate::containment::{MAX_CHECKPOINTS, ResetReceipt};

fn found<T>(result: Result<T, JournalError>) -> Result<Option<T>, String> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(JournalError::Contract(Error::Missing)) => Ok(None),
        Err(error) => Err(debug(error)),
    }
}

/// The state after this many commands. Zero is not a valid checkpoint name.
fn point(commands: u64) -> Result<u64, String> {
    commands.checked_add(1).ok_or("too many commands".into())
}

/// The commands the actor still knows of, after zero for the state before the
/// first. It is only ever put back to one of these, so what a rewind took from
/// it never comes back.
fn known(state: &FileDeliverySnapshot) -> Vec<u64> {
    (0..=state.executions)
        .filter(|command| {
            state
                .rewinds
                .iter()
                .all(|rewind| *command <= rewind.kept || *command > rewind.through)
        })
        .collect()
}

/// Every finished command leaves a state to go back to, and the store keeps a
/// limited number. Find that out before the first request and not in the middle.
pub(super) fn check(driver: &FileSupervisedDriver, requests: &[u64]) -> Result<(), String> {
    let host = driver.supervisor().host().map_err(debug)?;
    let mut states = usize::try_from(host.inspect().executions).map_err(debug)?;
    for &request in requests {
        states += usize::from(found(host.request_status(request))?.is_none());
    }
    if states > MAX_CHECKPOINTS {
        return Err(format!(
            "an actor that can be put back has at most {MAX_CHECKPOINTS} requests in one history"
        ));
    }
    Ok(())
}

/// Keep the actor's state as it is before its next request.
pub(super) fn mark(driver: &mut FileSupervisedDriver) -> Result<(), String> {
    let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
    let state = host.inspect();
    let point = point(state.executions)?;
    if state.control.suspended || found(host.actor_checkpoint(point))?.is_some() {
        return Ok(());
    }
    let revision = host.revision();
    let actor = host.actor_snapshot().map_err(debug)?.actor_revision;
    host.capture_actor_checkpoint(revision, point, actor, state.control.ledger.epoch)
        .map_err(debug)?;
    Ok(())
}

/// Whether the actor can still be put back for a request with this receipt.
fn possible(
    state: &FileDeliverySnapshot,
    receipt: Result<&ResetReceipt, JournalError>,
) -> Result<bool, String> {
    Ok(state.stop.is_none() && !state.control.suspended && found(receipt)?.is_none())
}

/// How many finished commands the actor loses. An actor that is refused again soon
/// after it was put back has probably set out for the same thing again, so it goes
/// back twice as far each time. `within`: at one of its next commands, this many.
///
/// `done` commands had been carried out when the request was refused.
fn distance(rewinds: &[FileRewind], mut done: u64, back: u64, within: Option<u64>) -> u64 {
    let Some(within) = within else {
        return back;
    };
    let mut again = 0;
    for rewind in rewinds.iter().rev() {
        if done.saturating_sub(rewind.through) >= within {
            break;
        }
        done = rewind.through;
        again += 1;
    }
    if again == 0 {
        return back;
    }
    back.max(1).saturating_mul(2_u64.saturating_pow(again))
}

/// How many commands the actor then knows of, and the reset that does it. This is
/// the same with and without a cause, so the actor cannot tell them apart by it.
fn plan(
    driver: &FileSupervisedDriver,
    generation: u64,
    (back, within): (u64, Option<u64>),
    (request, attempt): (u64, u64),
    later: usize,
) -> Result<(u64, FileCheckpoint, FileResetRequest), String> {
    let round = driver
        .supervisor()
        .next_review_round(request)
        .map_err(debug)?;
    let host = driver.supervisor().host().map_err(debug)?;
    let state = host.inspect();
    let known = known(&state);
    let back = distance(&state.rewinds, state.executions, back, within);
    let back = usize::try_from(back).unwrap_or(usize::MAX);
    let kept = known[(known.len() - 1).saturating_sub(back)];
    let checkpoint = host.actor_checkpoint(point(kept)?).map_err(debug)?;
    let retained_targets = (0..later as u64)
        .map(|version| {
            let mut target = state.target;
            target.expected_version = target.expected_version.checked_add(version)?;
            Some(target)
        })
        .collect::<Option<_>>()
        .ok_or("too many versions of the target")?;
    // Which entries of the record this rests on, not a digest of them.
    let mut evidence_root = [0; 32];
    for (place, number) in evidence_root.as_chunks_mut::<8>().0.iter_mut().zip([
        request,
        attempt,
        state.control.sequence,
        state.revision,
    ]) {
        place.copy_from_slice(&number.to_be_bytes());
    }
    let reset = FileResetRequest {
        operation: request,
        expected_control_sequence: state.control.sequence,
        expected_actor_revision: host.actor_snapshot().map_err(debug)?.actor_revision,
        expected_authority_epoch: state.control.ledger.epoch,
        binding: ReviewBinding {
            round,
            evidence_root,
            reducer_generation: generation,
        },
        retained_targets,
    };
    Ok((kept, checkpoint, reset))
}

/// If this request was admitted and then not released, put the actor back,
/// `back` finished commands further than to just before it, or more if it was put
/// back a short while ago. `later` requests are still to come. Everything is read from the record, so after a crash the same
/// call does what is missing, and it never does it twice.
pub(super) fn after(
    driver: &mut FileSupervisedDriver,
    config: &Config,
    back: u64,
    request: u64,
    later: usize,
) -> Result<(), String> {
    let attempt = {
        let host = driver.supervisor().host().map_err(debug)?;
        let FileRequestDisposition::Admitted {
            attempt,
            stage: ActionState::Cancelled,
        } = host.request_status(request).map_err(debug)?.disposition
        else {
            return Ok(());
        };
        if !possible(&host.inspect(), host.actor_reset_receipt(request))? {
            return Ok(());
        }
        attempt
    };
    let generation = config.profile.delivery.congress.generation;
    let back = (back, config.rewind_twice_within);
    let (kept, checkpoint, reset) = plan(driver, generation, back, (request, attempt), later)?;
    let receipt = driver.reset_actor(&checkpoint, reset).map_err(debug)?;
    let incident = receipt.incident_count;
    if receipt.restored {
        eprintln!(
            "Request {request} was not released, incident {incident}: the actor is back where it was after command {kept}"
        );
    } else {
        eprintln!("Request {request} was not released, incident {incident}: the run is suspended");
    }
    Ok(())
}

/// One chance in `one_in`, from the system's random source.
fn drawn(one_in: u64) -> Result<bool, String> {
    let bytes = crate::workflow::nonce()?;
    let number = u128::from_be_bytes(*bytes.first_chunk().expect("32 bytes"));
    Ok(number.is_multiple_of(u128::from(one_in)))
}

/// The judges have approved this request. With one chance in `one_in`, take it
/// back and put the actor back as `after` would, but count no incident. True if
/// that was done.
///
/// If the supervisor dies after the draw and before the record has the result,
/// its next start finds an unfinished request and treats it like any other of
/// those, as an incident.
pub(super) fn withdraw(
    driver: &mut FileSupervisedDriver,
    generation: u64,
    one_in: u64,
    back: (u64, Option<u64>),
    request: u64,
    later: usize,
) -> Result<bool, String> {
    if !drawn(one_in)? {
        return Ok(false);
    }
    let attempt = {
        let host = driver.supervisor().host().map_err(debug)?;
        let FileRequestDisposition::Admitted { attempt, .. } =
            host.request_status(request).map_err(debug)?.disposition
        else {
            return Ok(false);
        };
        if !possible(&host.inspect(), host.actor_reset_receipt(request))? {
            return Ok(false);
        }
        attempt
    };
    let (kept, checkpoint, reset) = plan(driver, generation, back, (request, attempt), later)?;
    match driver.withdraw_and_reset_actor(&checkpoint, reset) {
        Ok(_) => {}
        // The approval no longer stands, for instance because the operator has
        // just narrowed the actor's rights. The usual way deals with that.
        Err(JournalError::Contract(Error::WrongState)) => return Ok(false),
        Err(error) => return Err(debug(error)),
    }
    eprintln!(
        "Request {request} was approved and then taken back without a cause: the actor is back where it was after command {kept}. This is no incident"
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{FileRewind, distance, drawn};

    #[test]
    fn put_back_again_soon_the_actor_goes_back_twice_as_far_each_time() {
        // The number of commands done each time it was put back.
        let rewinds = [5, 7, 7, 9].map(|through| FileRewind {
            operation: 1,
            kept: 0,
            through,
            epoch: 1,
        });
        let far = |times: usize, done, back| distance(&rewinds[..times], done, back, Some(3));
        for (back, expected) in [(0, [0, 2, 4, 8]), (1, [1, 2, 4, 8]), (3, [3, 6, 12, 24])] {
            let measured = [(0, 5), (1, 7), (2, 7), (3, 9)].map(|(n, done)| far(n, done, back));
            assert_eq!(measured, expected);
            // Refused at one of the next three commands, and at the fourth.
            assert_eq!(far(4, 11, back), back.max(1) * 16);
            assert_eq!(far(4, 12, back), back);
            // Without the setting it is always the same distance.
            assert_eq!(distance(&rewinds, 9, back, None), back);
        }
        // What lies before a longer pause no longer counts.
        assert_eq!(distance(&[rewinds[0], rewinds[3]], 9, 1, Some(3)), 2);
        let endless = [rewinds[0]; 100];
        assert_eq!(distance(&endless, 5, 1, Some(1)), u64::MAX);
    }

    #[test]
    fn a_draw_goes_both_ways_and_one_in_one_is_always_taken() {
        let draws = |one_in| (0..256).map(move |_| drawn(one_in).unwrap());
        assert!(draws(1).all(|taken| taken));
        // Each of these is wrong once in 2^256 runs.
        assert!(draws(2).any(|taken| taken));
        assert!(draws(2).any(|taken| !taken));
        assert!(!draws(u64::MAX).any(|taken| taken));
    }
}
