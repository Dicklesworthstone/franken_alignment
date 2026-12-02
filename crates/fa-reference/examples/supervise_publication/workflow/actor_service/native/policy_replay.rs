//! Historical comparison from the original source-backed native recovery cursor.
use super::{Config, FileOversight, PublicationProfile, anchors, bootstrap, debug, operator, recipe};
use fa_reference::action::consequence::{
    delivery::persistent::{
        FileDeliverySnapshot,
        observed::stream::generated::checked::source::FileGeneratedSourceRecoveryStatus,
    },
    gate::containment::session::policy::Policy,
    policy_campaign::{PolicyReplayReport, ReplayLimits},
};
use std::path::{Path, PathBuf};

use super::evaluation::recovery::Requirements;
use super::super::andon_settings;
use crate::workflow::continuation::guarded::mediated::profile::Selection as TopologySelection;
use fa_reference::action::consequence::delivery::persistent::{
    JournalError, RecoveryReserve,
    observed::{
        guarded::{
            FileGuardSet, FileRecoveryRequirements,
            evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery,
            mediated::{FileMediatedRequirements, generated::FileMediatedGeneratedSourceRecovery},
        },
        stream::generated::checked::source::{
            FileGeneratedSourceRecovery, FileGeneratedSourceRecoveryProgress,
        },
    },
};

use std::{fs, io, os::unix::fs::MetadataExt};

/// Paths are operator-controlled for the duration of this read. Check existing
/// inode identities as well as canonical paths, including paths that do not yet
/// exist. A hard link or a symlink cannot turn a selected live input into an
/// independent recipe, candidate or archive.
struct ProtectedInput {
    path: PathBuf,
    inode: Option<(u64, u64)>,
}

impl ProtectedInput {
    fn resolve(path: &Path) -> Result<Self, String> {
        let path = operator::resolve(path)?;
        let inode = match fs::metadata(&path) {
            Ok(metadata) => Some((metadata.dev(), metadata.ino())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(debug(error)),
        };
        Ok(Self { path, inode })
    }

    fn check(inputs: &[Self], path: &Path) -> Result<(), String> {
        let candidate = Self::resolve(path)?;
        if inputs.iter().any(|input| {
            input.path.starts_with(&candidate.path)
                || candidate.path.starts_with(&input.path)
                || (input.inode.is_some() && input.inode == candidate.inode)
        }) {
            return Err("native replay input aliases the authority store, history anchor, or a live evidence source".into());
        }
        Ok(())
    }
}

pub(crate) struct NativePolicyReplay {
    recipe: PathBuf,
    custody: anchors::Selection,
    publication: Option<PublicationProfile>,
    protected: Vec<ProtectedInput>,
    topology: Option<TopologySelection>,
    accounting: Option<(andon_settings::Settings, Requirements)>,
}

impl NativePolicyReplay {
    pub(crate) fn admit(args: &[String], config: &Config) -> Result<Self, String> {
        // The caller has checked the closed option grammar. Admit all declared
        // paths before reading the candidate, archive, recipe or model assets.
        let mut protected = vec![
            ProtectedInput::resolve(&config.store)?,
            ProtectedInput::resolve(config.source.path())?,
        ];
        let option = |flag: &str| args[7..].chunks_exact(2)
            .find(|pair| pair[0] == flag).map(|pair| Path::new(&pair[1]));
        let publication = if let Some(path) = option("--publication-profile") {
            ProtectedInput::check(&protected, path)?;
            let publication = PublicationProfile::read(path)?;
            for source in publication.input_paths() {
                protected.push(ProtectedInput::resolve(source)?);
            }
            ProtectedInput::check(&protected, path)?;
            Some(publication)
        } else {
            None
        };
        let topology = option("--topology-profile").map(|path| {
            ProtectedInput::check(&protected, path)?;
            let topology = TopologySelection::read(path)?;
            if !topology.checkpoint_selected() || topology.retention_requested() {
                return Err("native policy replay requires a v2 input topology checkpoint without an output".into());
            }
            if let Some(publication) = &publication { publication.simple_limits()?; }
            Ok::<_, String>(topology)
        }).transpose()?;
        if let Some(topology) = &topology {
            for path in topology.next_input_paths() {
                protected.push(ProtectedInput::resolve(path)?);
            }
        }
        // These documents have distinct ownership. Check path and inode
        // aliases before opening historical archives or numerical assets.
        for path in [Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[6])]
            .into_iter().chain(args[7..].chunks_exact(2).map(|pair| Path::new(&pair[1])))
        {
            ProtectedInput::check(&protected, path)?;
            protected.push(ProtectedInput::resolve(path)?);
        }
        if let Some(topology) = &topology {
            for path in topology.historical_input_paths() {
                ProtectedInput::check(&protected, path)?;
                protected.push(ProtectedInput::resolve(path)?);
            }
        }
        ProtectedInput::check(&protected, Path::new(&args[4]))?;
        let custody = anchors::Options::from_paths(Some(args[6].clone()), None)?
            .admit(config, true)?
            .ok_or("native policy replay requires independent history custody")?;
        let accounting = match (option("--andon"), option("--evaluation-recovery")) {
            (Some(settings), Some(floors)) if topology.is_some() => {
                Some((andon_settings::Settings::read(settings)?, Requirements::read(floors)?))
            }
            (None, None) => None,
            _ => return Err("native accounted policy replay requires complete topology and evaluation inputs".into()),
        };
        Ok(Self { recipe: PathBuf::from(&args[4]), custody, publication, protected, topology, accounting })
    }

    pub(crate) fn read(
        self,
        config: &Config,
        candidate: Policy,
        limits: ReplayLimits,
        mut checkpoint: impl FnMut() -> Result<(), String>,
    ) -> Result<(FileDeliverySnapshot, PolicyReplayReport), String> {
        checkpoint()?;
        let anchor = self.custody.input().ok_or("missing native history anchor")?;
        let historical = self.topology.as_ref().map(|topology| {
            let history = topology.history(config, &mut checkpoint)?;
            let saved = history.checkpoint().ok_or("missing native topology checkpoint")?;
            let minimum = history.minimum(anchor, saved.minimum())?;
            Ok::<_, String>((history, minimum))
        }).transpose()?;
        checkpoint()?;
        let inputs = recipe::load_with_path_check(
            &self.recipe,
            config.profile.delivery.scope.tenant,
            config.profile.delivery.limits.bytes,
            |path| ProtectedInput::check(&self.protected, path),
        )?;
        checkpoint()?;
        let selected = bootstrap::selection(config, &inputs, self.publication.as_ref())?;
        let Some((history, minimum)) = historical else {
            let run = FileOversight::begin_open_generated_text_stream_from_source_anchored(
                &config.store, config.profile.clone(), &inputs.decoder, &inputs.tokenizer, selected, anchor,
            ).and_then(FileGeneratedSourceRecovery::require_unmediated).map_err(debug)?;
            return compare(run, &mut checkpoint, FileGeneratedSourceRecovery::progress,
                FileGeneratedSourceRecovery::advance, |run| run.finish_policy_replay(candidate, limits));
        };
        checkpoint()?;
        if let Some((settings, floors)) = self.accounting {
            let run = floors.begin_mediated(&settings, config, &inputs, selected, &history, anchor)?;
            history.check_extent(run.progress().total_events)?;
            compare(run, &mut checkpoint, FileMediatedAndonGeneratedSourceRecovery::progress,
                FileMediatedAndonGeneratedSourceRecovery::advance, |run| run.finish_policy_replay(candidate, limits))
        } else {
            let expected = FileMediatedRequirements {
                oversight: FileRecoveryRequirements {
                    guards: FileGuardSet {
                        stream: Some(inputs.stream), decoder: Some(inputs.decoder.clone()),
                        decoder_stop: None, source: Some(config.source_policy), identity: None,
                        campaigns: None, credential: None,
                    },
                    effective_policy: config.profile.delivery.policy.clone(),
                    credential_epoch: None, minimum,
                },
                topology: history.requirement.clone(), prediction: None, evaluation: None,
            };
            let run = FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
                &config.store, config.profile.clone(), &expected, &inputs.decoder, &inputs.tokenizer, selected, anchor,
            ).and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal())).map_err(debug)?;
            history.check_extent(run.progress().total_events)?;
            compare(run, &mut checkpoint, FileMediatedGeneratedSourceRecovery::progress,
                FileMediatedGeneratedSourceRecovery::advance, |run| run.finish_policy_replay(candidate, limits))
        }
    }
}

fn compare<R, T>(
    mut run: R,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
    progress: impl Fn(&R) -> FileGeneratedSourceRecoveryProgress,
    advance: impl Fn(&mut R, usize, usize) -> Result<FileGeneratedSourceRecoveryProgress, JournalError>,
    finish: impl FnOnce(R) -> Result<T, JournalError>,
) -> Result<T, String> {
    loop {
        checkpoint()?;
        let current = progress(&run);
        match current.status {
            FileGeneratedSourceRecoveryStatus::Ready => return finish(run).map_err(debug),
            FileGeneratedSourceRecoveryStatus::Replaying => {
                advance(&mut run, current.replayed_events, 1).map_err(debug)?;
            }
            status => return Err(format!("native policy replay interrupted: {status:?}")),
        }
    }
}
