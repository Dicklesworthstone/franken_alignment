//! Source-free inspection and administration of one independently retained mediated cut.
//! The original sealed recovery and unbound observer own every transition.
use super::{Settings, mutations, report, settings};
use crate::config::{Config, debug, read_regular};
use crate::profile::{Custody, ResumeProfile, SubmitProfile};
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::{
    persistent::{
        RecoveryReserve,
        observed::{
            FileOversight,
            driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
            guarded::{
                FileRecoveryRequirements, evaluation::andon::FileAndonRecoveryRequirements,
                mediated::FileTopologyRequirement, recovery::FileGuardedRecoveryStatus,
            },
        },
    },
    publication_gate::{MAX_PUBLICATION_BINDINGS, PublicationLimits},
};
use fa_reference::perimeter_inventory::{
    MAX_INVENTORY_BYTES,
    topology::{LoadedAuthorityTopology, MAX_TOPOLOGY_BYTES},
};
use fa_reference::strict_json::{self, Json, Limits};
use fa_reference::witness::refinement::RefinementBudget;
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
};

const PROFILE_BYTES: usize = 16 * 1024;
const RECOVERY_BYTES: usize = 2 * 1024 * 1024;

struct Profile {
    initial_topology: PathBuf,
    initial_inventory: PathBuf,
    source_checkpoint: PathBuf,
    output: Option<PathBuf>,
    publication: Option<PublicationLimits>,
}

impl Profile {
    fn read(path: &Path) -> Result<Self, String> {
        Self::decode(&read_regular(path, PROFILE_BYTES)?)
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let parsed = strict_json::parse(
            bytes,
            Limits {
                max_bytes: PROFILE_BYTES,
                max_depth: 4,
                max_items: 64,
                max_string_bytes: 4096,
            },
        )
        .map_err(debug)?;
        let mut fields = settings::object(parsed)?;
        if settings::take(&mut fields, "schema_version")?.as_str()
            != Some("fa.native-andon-topology/1")
        {
            return Err("unsupported native Andon topology profile".into());
        }
        let result = Self {
            initial_topology: path(settings::take(&mut fields, "initial_topology")?)?,
            initial_inventory: path(settings::take(&mut fields, "initial_inventory")?)?,
            source_checkpoint: path(settings::take(&mut fields, "source_checkpoint")?)?,
            output: match settings::take(&mut fields, "retain_checkpoint")? {
                Json::Null => None,
                value => Some(path(value)?),
            },
            publication: publication(settings::take(&mut fields, "publication")?)?,
        };
        settings::end(fields)?;
        Ok(result)
    }
}

/// Neither an initial graph nor a checkpoint alone selects the native guards.
/// Every selected contract is checked before the original cursor can fence.
pub(super) struct Selection {
    expected: FileAndonRecoveryRequirements,
    topology: FileTopologyRequirement,
    saved: TopologyCheckpoint,
    custody: Custody,
    output: Option<PathBuf>,
    inputs: Vec<PathBuf>,
}

impl Selection {
    pub(super) fn admit(
        config: &Config,
        settings: &Settings,
        recovery_path: &Path,
        profile_path: &Path,
        mutating: bool,
        original_inputs: &[&Path],
        checkpoint: &mut impl FnMut() -> Result<(), String>,
    ) -> Result<Self, String> {
        checkpoint()?;
        let profile = Profile::read(profile_path)?;
        let (custody, mut base, anchor_path) = recovery(config, settings, recovery_path)?;
        if custody.retention_requested() != mutating || profile.output.is_some() != mutating {
            return Err("mediated mutation requires new history and topology outputs; inspection requires neither".into());
        }
        checkpoint()?;
        let store = fs::canonicalize(&config.store).map_err(debug)?;
        let mut inputs = original_inputs
            .iter()
            .map(|path| identity(path))
            .collect::<Result<Vec<_>, _>>()?;
        for path in [
            profile_path,
            recovery_path,
            anchor_path.as_path(),
            profile.initial_topology.as_path(),
            profile.initial_inventory.as_path(),
            profile.source_checkpoint.as_path(),
        ] {
            let canonical = fs::canonicalize(path).map_err(debug)?;
            if canonical.starts_with(&store) {
                return Err(
                    "mediated Andon inputs require independent custody outside the authority store"
                        .into(),
                );
            }
            inputs.push(canonical);
        }
        inputs.push(identity(&config.source.path())?);
        if fs::canonicalize(&profile.initial_topology).map_err(debug)?
            == fs::canonicalize(&profile.initial_inventory).map_err(debug)?
        {
            return Err("initial topology and inventory require distinct inputs".into());
        }
        let topology = read_regular(&profile.initial_topology, MAX_TOPOLOGY_BYTES)?;
        checkpoint()?;
        let inventory = read_regular(&profile.initial_inventory, MAX_INVENTORY_BYTES)?;
        let initial =
            LoadedAuthorityTopology::from_json_bytes(&topology, &inventory).map_err(debug)?;
        checkpoint()?;
        let bytes = read_regular(&profile.source_checkpoint, MAX_TOPOLOGY_CHECKPOINT_BYTES)?;
        let saved =
            TopologyCheckpoint::read_trusted(&mut bytes.as_slice(), MAX_TOPOLOGY_CHECKPOINT_BYTES)
                .map_err(debug)?;
        if saved.history_anchor() != custody.anchor() {
            return Err(
                "source checkpoint and independent history anchor describe different cuts".into(),
            );
        }
        if !initial.graph().binds(
            config.profile.delivery.scope,
            config.profile.delivery.target,
        ) || !saved.expected().graph().binds(
            config.profile.delivery.scope,
            config.profile.delivery.target,
        ) {
            return Err(
                "topology does not bind the configured publication scope and target".into(),
            );
        }
        let floor = saved.minimum();
        base.minimum.journal_revision = base.minimum.journal_revision.max(floor.journal_revision);
        base.minimum.control_sequence = base.minimum.control_sequence.max(floor.control_sequence);
        base.minimum.authority_epoch = base.minimum.authority_epoch.max(floor.authority_epoch);
        let mut expected = settings.recovery_requirements(base)?;
        if let Some(publication) = profile.publication {
            expected = expected.require_publication(publication).map_err(debug)?;
        }
        let output = profile
            .output
            .map(|path| output_path(&path, &store))
            .transpose()?;
        if let Some(history) = custody.output_path() {
            if inputs.contains(&identity(history)?) {
                return Err(
                    "history output aliases an original mediated input or evidence source".into(),
                );
            }
            if output.as_deref() == Some(history) {
                return Err("history and topology outputs must be distinct new files".into());
            }
        }
        if output.as_ref().is_some_and(|path| inputs.contains(path)) {
            return Err(
                "topology output aliases an original mediated input or evidence source".into(),
            );
        }
        checkpoint()?;
        Ok(Self {
            expected,
            topology: FileTopologyRequirement {
                initial: initial.graph().clone(),
                current: saved.expected().graph().clone(),
                available: saved.available(),
            },
            saved,
            custody,
            output,
            inputs,
        })
    }

    /// Reserve a future evaluator listener before binding it. The selected
    /// filename cannot become a label, history archive or checkpoint destination.
    pub(super) fn check_socket(&self, socket: &Path, store: &Path) -> Result<(), String> {
        let socket = identity(socket)?;
        if socket.starts_with(fs::canonicalize(store).map_err(debug)?)
            || self.inputs.contains(&socket)
            || self.output.as_ref() == Some(&socket)
            || self
                .custody
                .output_path()
                .map(identity)
                .transpose()?
                .as_ref()
                == Some(&socket)
        {
            return Err(
                "evaluator socket aliases mediated input, output or authority custody".into(),
            );
        }
        Ok(())
    }

    pub(super) fn inspect(
        &self,
        config: &Config,
        settings: &Settings,
        checkpoint: &mut impl FnMut() -> Result<(), String>,
        out: &mut impl Write,
    ) -> Result<(), String> {
        checkpoint()?;
        let snapshot = FileOversight::read_mediated_andon_guarded(
            &config.store,
            &config.profile,
            &self.expected,
            &self.topology,
            &settings.protocol,
            self.custody.anchor(),
        )
        .map_err(debug)?;
        if snapshot.credibility.journal.revision != self.saved.history_anchor().revision() {
            return Err(
                "journal advanced beyond the independently retained source checkpoint".into(),
            );
        }
        checkpoint()?;
        report(
            "inspect",
            true,
            false,
            &snapshot.credibility.journal,
            &snapshot.credibility.report,
            &snapshot.accounting,
            out,
        )
    }

    pub(super) fn assess(
        &self,
        config: &Config,
        settings: &Settings,
        mutation: &mutations::Mutation,
        checkpoint: &mut impl FnMut() -> Result<(), String>,
        clock: &mut impl FnMut() -> Result<ElapsedTick, String>,
        out: &mut impl Write,
    ) -> Result<(), String> {
        if !matches!(mutation, mutations::Mutation::Assess { .. }) {
            return Err("mediated historical accounting admits independent assessment only".into());
        }
        self.mutate(config, settings, mutation, checkpoint, clock, out)
    }

    pub(super) fn mutate(
        &self,
        config: &Config,
        settings: &Settings,
        mutation: &mutations::Mutation,
        checkpoint: &mut impl FnMut() -> Result<(), String>,
        clock: &mut impl FnMut() -> Result<ElapsedTick, String>,
        out: &mut impl Write,
    ) -> Result<(), String> {
        if matches!(mutation, mutations::Mutation::Promote(_)) && settings.joint.is_none() {
            return Err(
                "operator promotion requires an explicit joint native Andon /2 profile".into(),
            );
        }
        let operation = mutation.operation();
        let output = self
            .output
            .as_deref()
            .ok_or("mediated mutation needs paired retained outputs")?;
        if !self.custody.retention_requested() {
            return Err("mediated mutation needs paired retained outputs".into());
        }
        checkpoint()?;
        let mut recovery = FileOversight::begin_open_mediated_andon_guarded_anchored(
            &config.store,
            config.profile.clone(),
            &self.expected,
            &self.topology,
            &settings.protocol,
            self.custody.anchor(),
        )
        .map_err(debug)?
        .require_recovery_reserve(RecoveryReserve::terminal())
        .map_err(debug)?;
        if recovery.progress().total_events as u64 != self.saved.history_anchor().revision() {
            return Err("journal advanced beyond the independently retained source checkpoint; no recovery Fence".into());
        }
        loop {
            checkpoint()?;
            let progress = recovery.progress();
            if progress.status == FileGuardedRecoveryStatus::Ready {
                break;
            }
            recovery
                .advance(progress.replayed_events, 1)
                .map_err(debug)?;
        }
        let (mut host, roles) = recovery.finish().map_err(|error| format!(
            "mediated Andon recovery is unconfirmed: {}; keep the previous pair; no mutation attempted", debug(error)))?;
        let fence = host.revision();
        let evaluator = roles
            .evaluator
            .as_ref()
            .expect("complete native evaluated recovery");
        let outcome = if host.inspect().stop.is_some() {
            Err(format!(
                "a stopped owner cannot start historical {operation}"
            ))
        } else {
            mutation.apply(&mut host, evaluator, checkpoint, clock)
        };
        let deadline = checkpoint();
        if let Some(failure) = host.storage_failure() {
            return Err(format!(
                "{operation} persistence is unconfirmed after recovery revision {fence}; {failure:?}; keep the previous history/topology pair; no stale successor was exported"
            ));
        }
        // Keep the unbound original observer until BOTH outputs have been
        // attempted. No source can consume work behind this retained cut.
        let saved = match mutation {
            mutations::Mutation::Assess { .. } => roles
                .topology_observer
                .evaluated_topology_checkpoint(&host, &self.saved),
            mutations::Mutation::Window(budget) => roles
                .topology_observer
                .registered_andon_window_topology_checkpoint(&host, &self.saved, *budget),
            mutations::Mutation::Promote(request) => roles
                .topology_observer
                .promoted_credibility_topology_checkpoint(&host, &self.saved, request),
        }
        .map_err(debug);
        let history = host
            .history_anchor_after(self.custody.anchor())
            .map_err(debug);
        let (retained_history, retained_source, revision) = match (history, saved) {
            (Ok(history), Ok(saved)) if saved.history_anchor() == &history => {
                let retained_history = self.custody.retain(&history);
                let retained_source = retain_source(output, &saved);
                (
                    retained_history,
                    retained_source,
                    Some(saved.history_anchor().revision()),
                )
            }
            (history, saved) => {
                let errors = [history.err(), saved.err()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("; ");
                let error = format!(
                    "acknowledged history/topology pairing failed: {errors}; keep previous custody"
                );
                (Err(error.clone()), Err(error), None)
            }
        };
        let status = match &outcome {
            Ok(true) => "applied",
            Ok(false) => "already_applied",
            Err(_) => "refused",
        };
        let reported = (|| -> Result<(), String> {
            let mut state = Vec::new();
            report(
                operation,
                false,
                retained_history.is_ok(),
                &host.inspect(),
                &host.credibility_report().map_err(debug)?,
                host.andon_ledger().map_err(debug)?,
                &mut state,
            )?;
            let source_revision = revision.map_or("null".to_owned(), |n| format!("\"{n}\""));
            write!(out, "{{\"schema_version\":\"fa.native-andon-mutation-result/2\",\"status\":\"{status}\",\"recovery_fence_revision\":\"{fence}\",\"topology_checkpoint_retained\":{},\"topology_checkpoint_revision\":{source_revision},\"state\":", retained_source.is_ok()).map_err(debug)?;
            out.write_all(&state).map_err(debug)?;
            if outcome.is_ok() {
                mutation.report_promotion(&host, out)?;
            }
            writeln!(out, "}}")
                .and_then(|()| out.flush())
                .map_err(debug)
        })();
        let errors = [
            outcome.map(|_| ()),
            deadline,
            retained_history,
            retained_source,
            reported,
        ]
        .into_iter()
        .filter_map(Result::err)
        .collect::<Vec<_>>();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "native mediated {operation} {status}; acknowledged revision {}: {}; no operation was retried",
                host.revision(),
                errors.join("; ")
            ))
        }
    }
}

fn recovery(
    config: &Config,
    settings: &Settings,
    path: &Path,
) -> Result<(Custody, FileRecoveryRequirements, PathBuf), String> {
    let bytes = read_regular(path, RECOVERY_BYTES)?;
    let json = strict_json::parse(
        &bytes,
        Limits {
            max_bytes: RECOVERY_BYTES,
            max_depth: 12,
            max_items: 16_384,
            max_string_bytes: 1_048_576,
        },
    )
    .map_err(debug)?;
    let input = self::path(
        json.get("history_anchor")
            .ok_or("missing independent history anchor")?
            .clone(),
    )?;
    let (custody, expected) = match json.get("schema_version").and_then(Json::as_str) {
        Some("fa.guarded-resume/1") => {
            let profile = ResumeProfile::decode(&bytes)?;
            (
                profile.admit(config)?,
                settings
                    .requirements(config, profile.minimum())?
                    .base()
                    .clone(),
            )
        }
        Some("fa.guarded-submit/1" | "fa.guarded-submit/2") => {
            let profile = SubmitProfile::decode(&bytes)?;
            (profile.admit(config)?, profile.requirements(config))
        }
        _ => {
            return Err(
                "mediated accounting requires an explicit guarded resume or submit profile".into(),
            );
        }
    };
    Ok((custody, expected, input))
}

fn publication(value: Json) -> Result<Option<PublicationLimits>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let mut fields = settings::object(value)?;
    let bindings = usize::try_from(settings::number(&mut fields, "bindings")?).map_err(debug)?;
    let mut validation = settings::object(settings::take(&mut fields, "validation")?)?;
    let budget = RefinementBudget {
        steps: settings::number(&mut validation, "steps")?,
        value_bytes: settings::number(&mut validation, "value_bytes")?,
    };
    settings::end(fields)?;
    settings::end(validation)?;
    if !(1..=MAX_PUBLICATION_BINDINGS).contains(&bindings) {
        return Err("publication binding limit is outside the original bound".into());
    }
    Ok(Some(PublicationLimits {
        bindings,
        validation: budget,
    }))
}

fn path(value: Json) -> Result<PathBuf, String> {
    let value = value.as_str().ok_or("topology custody path must be text")?;
    let path = PathBuf::from(value);
    if value.as_bytes().contains(&0)
        || !path.is_absolute()
        || path.file_name().is_none()
        || path
            .components()
            .any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
    {
        return Err("topology custody requires normalized absolute file paths".into());
    }
    Ok(path)
}

// Resolve existing ancestors so even an absent future source or listener has
// one custody identity. Existing symlink ancestors cannot hide an output alias.
fn identity(path: &Path) -> Result<PathBuf, String> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(debug)?.join(path)
    };
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err("custody paths cannot contain parent traversal".into());
    }
    let mut at = path.as_path();
    let mut missing = Vec::new();
    loop {
        match fs::canonicalize(at) {
            Ok(mut resolved) => {
                for part in missing.iter().rev() {
                    resolved.push(part);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                missing.push(
                    at.file_name()
                        .ok_or("custody path lacks existing ancestor")?
                        .to_owned(),
                );
                at = at.parent().ok_or("custody path lacks existing ancestor")?;
            }
            Err(error) => return Err(debug(error)),
        }
    }
}

fn output_path(path: &Path, store: &Path) -> Result<PathBuf, String> {
    let parent =
        fs::canonicalize(path.parent().ok_or("topology output needs a parent")?).map_err(debug)?;
    if !fs::metadata(&parent).map_err(debug)?.is_dir() {
        return Err("topology output parent is not a directory".into());
    }
    let output = parent.join(path.file_name().ok_or("topology output needs a filename")?);
    if output.starts_with(store) {
        return Err("topology output must be outside the authority store".into());
    }
    match fs::symlink_metadata(&output) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(output),
        Err(error) => Err(debug(error)),
        Ok(_) => {
            Err("topology output must be a new file; previous custody is never replaced".into())
        }
    }
}

fn retain_source(path: &Path, saved: &TopologyCheckpoint) -> Result<(), String> {
    let parent =
        File::open(path.parent().ok_or("topology output needs a parent")?).map_err(debug)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(debug)?;
    saved
        .write_to(&mut file, MAX_TOPOLOGY_CHECKPOINT_BYTES)
        .map_err(debug)?;
    file.sync_all().map_err(debug)?;
    parent.sync_all().map_err(debug)
}

#[cfg(test)]
#[path = "topology/tests.rs"]
mod tests;
