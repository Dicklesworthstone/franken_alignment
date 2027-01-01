//! Continue the ORIGINAL mediated domain; never reopen through a weaker profile.
//! Historical requests stay query-only and never consume the next live source.
#[path = "mediated/custody.rs"]
mod custody;
#[path = "mediated/profile.rs"]
pub(crate) mod profile;
use super::super::{checkpoint as source_checkpoint, from_recovered_with_topology_retaining};
use super::{
    ActionState, Config, Continuation, Deadline, ElapsedTick, FileGuardedRecoveryStatus,
    FileOversight, JournalError, PeerProfile, Reconciliation, RecoveryReserve, RunResult,
    Submission, SubmitProfile, acknowledged, combine_failure, debug, plus, retain, unconfirmed,
};
#[cfg(test)]
use super::{FileGuardSet, FileRecoveryRequirements};
use crate::publication::PublicationProfile;
use crate::recover_stop::guarded::Custody;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::recovery::FilePublicationRecoveryRequirements;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    mediated::FileMediatedRequirements,
    recovery::mediated::{FileMediatedRecovery, ReconciledMediatedOwner},
};
use fa_reference::action::consequence::delivery::persistent::{
    observed::driver::topology::checkpoint::TopologyCheckpoint, requests::PendingReconciliations,
};
use fa_reference::action::consequence::oversight::actor_wire::{
    Command, MAX_FRAME_BYTES, decode_command,
};
use profile::Selection;
use std::{
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

#[cfg(test)]
fn submit<F>(
    config: Config,
    submission: Submission<'_>,
    topology: &Selection,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    submit_selected(config, submission, topology, None, time)
}

fn submit_selected<F>(
    config: Config,
    submission: Submission<'_>,
    topology: &Selection,
    publication: Option<&PublicationProfile>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    let started = Instant::now();
    submit_selected_with_elapsed(
        config,
        submission,
        topology,
        publication,
        time,
        started,
        &mut || started.elapsed(),
    )
}

#[cfg(test)]
fn submit_with_elapsed<F>(
    config: Config,
    submission: Submission<'_>,
    topology: &Selection,
    time: F,
    started: Instant,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    submit_selected_with_elapsed(config, submission, topology, None, time, started, elapsed)
}

fn submit_selected_with_elapsed<F>(
    config: Config,
    submission: Submission<'_>,
    topology: &Selection,
    publication: Option<&PublicationProfile>,
    mut time: F,
    started: Instant,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    // Checked mode is independently selected, never inferred from the journal.
    // A richer profile cannot be reduced to just its numerical witness limits.
    // This preflight reads no capture, clock, topology source or canonical store.
    let publication_limits = publication
        .map(PublicationProfile::simple_limits)
        .transpose()?;
    let publication_requirements = FilePublicationRecoveryRequirements {
        validation: publication_limits,
        feed: None,
        joint: None,
    };
    let Submission {
        document,
        profile,
        peers,
        credibility,
    } = submission;
    let Command::Submit { request, proposal } = decode_command(document).map_err(debug)? else {
        return Err("mediated submit requires an original submit document".into());
    };
    if config.profile.delivery.clock_domain != crate::config::CLOCK_DOMAIN {
        return Err("mediated submit requires the configured Unix-millisecond clock domain".into());
    }
    if let Some(peers) = peers {
        peers.check_host(&config)?;
    }
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || {
        if elapsed() >= wall {
            Err("mediated submission recovery replay deadline reached".to_owned())
        } else {
            Ok(())
        }
    };
    checkpoint()?;
    let runtime_deadline = plus(time(), config.timing.runtime_ms)?;
    let custody = profile.admit(&config)?;
    // Admit independent successor destinations before the native recovery can
    // acknowledge any work. This needs no next-source document or observer.
    let source_output = custody::admit(&config, &custody, topology, request, peers)?;
    checkpoint()?;
    let Recovered {
        native:
            ReconciledMediatedOwner {
                mut owner,
                roles,
                outcomes,
            },
        history,
        checkpoint: saved,
    } = recover(
        &config,
        profile,
        &custody,
        topology,
        publication_requirements,
        &Deadline {
            logical: runtime_deadline,
            started,
            wall,
        },
        &mut checkpoint,
        &mut time,
    )?;
    let revision = owner.revision();
    let prepared = (|| {
        require_settled(&owner, &outcomes)?;
        if owner.publication_validation_profile().map_err(debug)? != publication_limits {
            return Err(
                "mediated submit requires its matching explicit publication profile".into(),
            );
        }
        match owner.request_status(request) {
            Ok(_) => return Ok(None),
            Err(JournalError::Contract(Error::Missing)) => {}
            Err(error) => return Err(debug(error)),
        }
        if owner.inspect().stop.is_some() {
            return Err("the original domain is terminally stopped".into());
        }
        let deadline = Deadline {
            logical: proposal.deadline.min(runtime_deadline),
            started,
            wall,
        };
        deadline.check(time())?;
        let next = topology.next(&config, history, &mut checkpoint)?;
        deadline.check(time())?;
        // Restore independently retained source work on unavailable coverage.
        // Native rebind advances generations and revokes authority, not certifies.
        let selected = next.bind(&mut owner, roles.topology_observer)?;
        // Transfer custody before the shared post-rebind deadline check so an
        // expiry can still retain the acknowledged rebind and source counters.
        Ok::<_, String>(Some(selected))
    })();
    let selected = match prepared {
        Ok(selected) => selected,
        Err(error) => {
            let retained =
                custody::retain_recovered(&custody, source_output.as_ref(), saved.as_ref(), &owner);
            let error = combine_failure(Some(error), retained.err()).expect("preparation refusal");
            return Err(acknowledged(revision, &error));
        }
    };
    let (selected, checkpoint_output) = match selected {
        Some((source, output)) => (Some(source), output),
        None => (None, None),
    };
    // SAME source acquisition, initial native certification, post-read clock,
    // helper congress, human approval, final automatic topology check and cleanup
    // as creation. No actor epoch, target, payload or deadline is rewritten.
    let result = from_recovered_with_topology_retaining(
        config,
        owner,
        roles.oversight.human,
        Continuation {
            document,
            request,
            proposal,
            peers,
            publication,
            credibility,
            runtime_deadline,
            started,
        },
        selected,
        time,
        |host, topology| {
            // A rebound source always supplies its actual current custody.
            // Never fall back to the earlier recovery cut after source work.
            let source =
                source_output
                    .as_ref()
                    .map_or(Ok(()), |archive| match checkpoint_output.as_ref() {
                        Some(output) => output
                            .capture(host, topology)
                            .and_then(|saved| archive.retain(&saved)),
                        None => custody::retain_unchanged(archive, saved.as_ref(), host),
                    });
            source_checkpoint::combine(retain(&custody, host), source)
        },
    );
    match result {
        Ok(mut result) => {
            result.failure = result.failure.map(|error| acknowledged(revision, &error));
            Ok(result)
        }
        Err(error) => Err(acknowledged(revision, &error)),
    }
}

/// One original replay/finalization shared by finite submission and live Tower
/// intake. The saved successor is source-free custody for receipt-only recovery
/// and failures before new-source rebind; it grants no fresh certification.
pub(crate) struct Recovered {
    pub native: ReconciledMediatedOwner,
    pub history: profile::History,
    pub checkpoint: Option<TopologyCheckpoint>,
}

/// Complete replay without publishing a live owner or consuming its Fence.
/// A live service may instead pass this SAME Ready cursor to authenticated
/// admission Stop. The independent requirements and source cut stay attached.
pub(crate) struct ReadyRecovery {
    pub recovery: FileMediatedRecovery,
    pub history: profile::History,
}

impl ReadyRecovery {
    pub(crate) fn finish<F>(self, deadline: &Deadline, time: &mut F) -> Result<Recovered, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let ReadyRecovery { recovery, history } = self;
        let now = time();
        deadline.check(now)?;
        let (native, saved) = match history.checkpoint() {
            Some(saved) => recovery
                .finish_reconciled_with_checkpoint(saved, || now)
                .map(|(owner, checkpoint)| (owner, Some(checkpoint))),
            None => recovery
                .finish_reconciled(|| now)
                .map(|owner| (owner, None)),
        }
        .map_err(unconfirmed)?;
        Ok(Recovered {
            native,
            history,
            checkpoint: saved,
        })
    }
}

pub(crate) fn recover<F>(
    config: &Config,
    profile: &SubmitProfile,
    custody: &Custody,
    topology: &Selection,
    publication_requirements: FilePublicationRecoveryRequirements,
    deadline: &Deadline,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
    time: &mut F,
) -> Result<Recovered, String>
where
    F: FnMut() -> ElapsedTick,
{
    ready(
        config,
        profile,
        custody,
        topology,
        publication_requirements,
        checkpoint,
    )?
    .finish(deadline, time)
}

pub(crate) fn ready(
    config: &Config,
    profile: &SubmitProfile,
    custody: &Custody,
    topology: &Selection,
    publication_requirements: FilePublicationRecoveryRequirements,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
) -> Result<ReadyRecovery, String> {
    // Only independent historical contracts are loaded before recovery. A known
    // request never needs the next live files, source read, helper or human key.
    let history = topology.history(config, checkpoint)?;
    let mut oversight = profile.requirements(config);
    oversight.minimum = history.minimum(custody.anchor(), profile.minimum())?;
    let expected = FileMediatedRequirements {
        oversight,
        topology: history.requirement.clone(),
        prediction: None,
        evaluation: None,
    };
    let mut recovery = FileOversight::begin_open_mediated_guarded_anchored(
        &config.store,
        config.profile.clone(),
        &expected,
        custody.anchor(),
    )
    .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
    .and_then(|run| run.require_publication_profile(publication_requirements))
    .map_err(unconfirmed)?;
    history.check_extent(recovery.progress().total_events)?;
    loop {
        checkpoint()?;
        let progress = recovery.progress();
        if progress.status == FileGuardedRecoveryStatus::Ready {
            break;
        }
        recovery
            .advance(progress.replayed_events, 1)
            .map_err(unconfirmed)?;
    }
    Ok(ReadyRecovery { recovery, history })
}

pub(crate) fn require_settled(
    owner: &FileOversight,
    outcomes: &PendingReconciliations,
) -> Result<(), String> {
    let outstanding = owner.inspect().control.ledger.stages.values().any(|stage| {
        matches!(
            stage,
            ActionState::Dispatching | ActionState::Unknown | ActionState::IrrecoverablyUnknown
        )
    });
    if outstanding
        || outcomes
            .values()
            .any(|result| !matches!(result, Ok(Reconciliation::Resolved(_))))
    {
        Err("unresolved prior deliveries; no new work admitted; charges remain in the original ledger".into())
    } else {
        Ok(())
    }
}

const USAGE: &str = "usage: supervise_publication submit CONFIG SUBMIT_JSON --guarded RECOVERY_PROFILE --topology-profile TOPOLOGY_PROFILE [--publication-profile WITNESS_PROFILE] [--reviewer-profile REVIEWER_JSON] [--credibility-activation EVIDENCE_FILE]";

pub(super) fn command(
    args: &[String],
    credibility: Option<&Path>,
    out: &mut impl Write,
) -> Result<(), String> {
    let (args, publication_path) = publication_option(args)?;
    let (recovery_path, topology_path, peer_path) = arguments(&args)?;
    let config = Config::read(Path::new(&args[1]))?;
    let document = crate::config::read_regular(Path::new(&args[2]), MAX_FRAME_BYTES)?;
    let recovery = SubmitProfile::read(recovery_path)?;
    let topology = Selection::read(topology_path)?;
    let peers = peer_path.map(PeerProfile::read).transpose()?;
    let publication = publication_path.map(PublicationProfile::read).transpose()?;
    let result = submit_selected(
        config,
        Submission {
            document: &document,
            profile: &recovery,
            peers: peers.as_ref(),
            credibility,
        },
        &topology,
        publication.as_ref(),
        crate::workflow::clock,
    )?;
    super::emit(result, out)
}

// Validate the entire pair grammar before removing the one optional profile.
// A missing option value cannot consume another flag or be repaired by removal.
fn publication_option(args: &[String]) -> Result<(Vec<String>, Option<&Path>), String> {
    if !matches!(args.len(), 7 | 9 | 11)
        || args[0] != "submit"
        || args[1..3]
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut stripped = args[..3].to_vec();
    let mut publication = None;
    for pair in args[3..].as_chunks::<2>().0 {
        if pair[1].is_empty() || pair[1].starts_with("--") {
            return Err(USAGE.into());
        }
        if pair[0] == "--publication-profile" {
            if publication.is_some() {
                return Err(USAGE.into());
            }
            publication = Some(Path::new(&pair[1]));
        } else {
            stripped.extend_from_slice(pair);
        }
    }
    // Own all duplicate/unknown flags before opening a single input file.
    arguments(&stripped)?;
    Ok((stripped, publication))
}

fn arguments(args: &[String]) -> Result<(&Path, &Path, Option<&Path>), String> {
    if !matches!(args.len(), 7 | 9) || args[0] != "submit" {
        return Err(USAGE.into());
    }
    let (mut recovery, mut topology, mut peers) = (None, None, None);
    for pair in args[3..].as_chunks::<2>().0 {
        let selected = match pair[0].as_str() {
            "--guarded" => &mut recovery,
            "--topology-profile" => &mut topology,
            "--reviewer-profile" => &mut peers,
            _ => return Err(USAGE.into()),
        };
        if selected.is_some() || pair[1].is_empty() || pair[1].starts_with("--") {
            return Err(USAGE.into());
        }
        *selected = Some(Path::new(&pair[1]));
    }
    Ok((recovery.ok_or(USAGE)?, topology.ok_or(USAGE)?, peers))
}

#[cfg(test)]
#[path = "mediated/checked.rs"]
mod checked;
#[cfg(test)]
#[path = "mediated/tests.rs"]
mod tests;
