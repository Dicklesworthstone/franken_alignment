//! Historical comparison from the original source-backed native recovery cursor.
use super::{
    Config, FileOversight, PublicationProfile, anchors, bootstrap, debug, evaluation::recovery::Requirements,
    historical_input::{ProtectedInput, finish_replay}, recipe, recovery_requirements, topology,
};
use super::super::andon_settings;
use crate::workflow::continuation::guarded::mediated::profile::Selection as TopologySelection;
use fa_reference::action::consequence::{
    delivery::persistent::{FileDeliverySnapshot, observed::guarded::{
        evaluation::andon::generated::{FileAndonGeneratedSourceRecovery, FileMediatedAndonGeneratedSourceRecovery},
        generated_recovery::FileGuardedGeneratedSourceRecovery,
        mediated::generated::FileMediatedGeneratedSourceRecovery,
    }},
    gate::containment::session::policy::Policy,
    policy_campaign::{PolicyReplayReport, ReplayLimits},
};
use fa_reference::action::consequence::delivery::persistent::observed::stream::generated::checked::source::FileGeneratedSourceRecovery;
use std::path::{Path, PathBuf};

pub(crate) struct NativePolicyReplay {
    recipe: PathBuf,
    custody: anchors::Selection,
    publication: Option<PublicationProfile>,
    protected: Vec<ProtectedInput>,
    topology: Option<TopologySelection>,
    accounting: Option<(andon_settings::Settings, Requirements)>,
    governed: Option<recovery_requirements::Selection>,
}

impl NativePolicyReplay {
    pub(crate) fn admit(args: &[String], config: &Config) -> Result<Self, String> {
        // The caller has checked the closed option grammar. Admit all declared
        // paths before reading the candidate, archive, recipe or model assets.
        let mut protected = vec![
            ProtectedInput::resolve(&config.store)?,
            ProtectedInput::resolve(config.source.path())?,
        ];
        let option = |flag: &str| {
            args[7..]
                .as_chunks::<2>()
                .0
                .iter()
                .find(|pair| pair[0] == flag)
                .map(|pair| Path::new(&pair[1]))
        };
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
            Ok::<_, String>(topology)
        }).transpose()?;
        if let Some(topology) = &topology {
            for path in topology.next_input_paths() {
                protected.push(ProtectedInput::resolve(path)?);
            }
        }
        // These documents have distinct ownership. Check path and inode
        // aliases before opening historical archives or numerical assets.
        for path in [
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[6]),
        ]
        .into_iter()
        .chain(
            args[7..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| Path::new(&pair[1])),
        ) {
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
        let accounting =
            match (option("--andon"), option("--evaluation-recovery")) {
                (Some(settings), Some(floors)) => {
                    if let Some(publication) = &publication {
                        publication.check_native_evaluation()?;
                    }
                    Some((
                        andon_settings::Settings::read(settings)?,
                        Requirements::read(floors)?,
                    ))
                }
                (None, None) => None,
                _ => return Err(
                    "native accounted policy replay requires both accounting and evaluation floors"
                        .into(),
                ),
            };
        let governed = option("--recovery-requirements")
            .map(|path| recovery_requirements::Selection::read_historical(path, config))
            .transpose()?;
        Ok(Self {
            recipe: PathBuf::from(&args[4]),
            custody,
            publication,
            protected,
            topology,
            accounting,
            governed,
        })
    }

    pub(crate) fn read(
        self,
        config: &Config,
        candidate: Policy,
        limits: ReplayLimits,
        mut checkpoint: impl FnMut() -> Result<(), String>,
    ) -> Result<(FileDeliverySnapshot, PolicyReplayReport), String> {
        checkpoint()?;
        let anchor = self
            .custody
            .input()
            .ok_or("missing native history anchor")?;
        let historical = self
            .topology
            .as_ref()
            .map(|topology| {
                let history = topology.history(config, &mut checkpoint)?;
                let saved = history
                    .checkpoint()
                    .ok_or("missing native topology checkpoint")?;
                history.minimum(anchor, saved.minimum())?;
                Ok::<_, String>(history)
            })
            .transpose()?;
        checkpoint()?;
        let inputs = recipe::load_with_path_check(
            &self.recipe,
            config.profile.delivery.scope.tenant,
            config.profile.delivery.limits.bytes,
            |path| ProtectedInput::check(&self.protected, path),
        )?;
        checkpoint()?;
        let selected = bootstrap::selection(config, &inputs, self.publication.as_ref())?;
        let governed = self
            .governed
            .as_ref()
            .map(|requirements| requirements.requirements(config, &inputs));
        let Some(history) = historical else {
            if let Some((settings, floors)) = self.accounting {
                let expected = floors.expected_with_inventory(
                    &settings,
                    config,
                    &inputs,
                    &selected,
                    governed.as_ref(),
                )?;
                let run = FileOversight::begin_open_andon_guarded_generated_text_stream_from_source_anchored(
                    &config.store, config.profile.clone(), &expected, &inputs.decoder,
                    &inputs.tokenizer, selected, &settings.protocol, anchor,
                ).map_err(debug)?;
                return finish_replay(
                    run,
                    &mut checkpoint,
                    FileAndonGeneratedSourceRecovery::progress,
                    FileAndonGeneratedSourceRecovery::advance,
                    |run| run.finish_policy_replay(candidate, limits),
                );
            }
            if let Some(expected) = governed {
                let run =
                    FileOversight::begin_open_guarded_generated_text_stream_from_source_anchored(
                        &config.store,
                        config.profile.clone(),
                        &expected,
                        &inputs.decoder,
                        &inputs.tokenizer,
                        selected,
                        anchor,
                    )
                    .map_err(debug)?;
                return finish_replay(
                    run,
                    &mut checkpoint,
                    FileGuardedGeneratedSourceRecovery::progress,
                    FileGuardedGeneratedSourceRecovery::advance,
                    |run| run.finish_policy_replay(candidate, limits),
                );
            }
            let run = FileOversight::begin_open_generated_text_stream_from_source_anchored(
                &config.store,
                config.profile.clone(),
                &inputs.decoder,
                &inputs.tokenizer,
                selected,
                anchor,
            )
            .and_then(FileGeneratedSourceRecovery::require_unmediated)
            .map_err(debug)?;
            return finish_replay(
                run,
                &mut checkpoint,
                FileGeneratedSourceRecovery::progress,
                FileGeneratedSourceRecovery::advance,
                |run| run.finish_plain_policy_replay(candidate, limits),
            );
        };
        checkpoint()?;
        if let Some((settings, floors)) = self.accounting {
            let run = floors.begin_mediated_with_inventory(
                &settings,
                config,
                &inputs,
                selected,
                &history,
                anchor,
                governed.as_ref(),
            )?;
            history.check_extent(run.progress().total_events)?;
            finish_replay(
                run,
                &mut checkpoint,
                FileMediatedAndonGeneratedSourceRecovery::progress,
                FileMediatedAndonGeneratedSourceRecovery::advance,
                |run| run.finish_policy_replay(candidate, limits),
            )
        } else {
            let run = topology::begin_original_with_inventory(
                config, &inputs, selected, &history, anchor, governed,
            )?;
            history.check_extent(run.progress().total_events)?;
            finish_replay(
                run,
                &mut checkpoint,
                FileMediatedGeneratedSourceRecovery::progress,
                FileMediatedGeneratedSourceRecovery::advance,
                |run| run.finish_policy_replay(candidate, limits),
            )
        }
    }
}
