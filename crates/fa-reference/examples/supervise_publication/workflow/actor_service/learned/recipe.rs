//! Bounded, independently provisioned learned generation and native review inputs.
#[path = "joint.rs"]
pub(super) mod joint;
#[path = "recovery_policy.rs"]
mod recovery_policy;
#[path = "weights.rs"]
pub(super) mod weights;
use super::super::tokenizer::TokenizerInput;
use super::{
    fields::{Assets, Fields, MAX_DATA_BYTES, path},
    fit,
    forecast::ForecastInput,
    monitor::MonitorInput,
    native::NativeRoster,
    process::ProcessRecipe,
};
use crate::config::{Config, debug, read_regular};
use fa_reference::action::consequence::activation::monitor::{
    decoder::sampled::{
        config::{MAX_SAMPLING_CONFIG_BYTES, SamplingConfig},
        generation::tokenizer::{MAX_INPUT_BYTES, TokenizationBudget},
    },
    learned::model::KvTap,
};
use fa_reference::action::consequence::activation::probe::training::decoder::kv::MAX_KV_MONITOR_ARTIFACT_BYTES;
use fa_reference::action::consequence::activation::probe::{
    LinearProbe,
    learned::{KvGroup, KvRow, LearnedProbeWork},
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderIdentity,
    safetensors::{
        MAX_WEIGHT_FILE_BYTES, MAX_WEIGHT_HEADER_BYTES,
        pretrained::{LlamaConfig, MAX_CONFIG_BYTES},
    },
    sampling::monitored::{GenerationBudget, GenerationTelemetryBudget, MAX_GENERATION_TOKENS},
};
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::replay::archive::MAX_FIT_ARCHIVE_BYTES;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::anchored::FileHistoryAnchor;
use fa_reference::action::consequence::delivery::persistent::observed::{
    decoder::learned::FileLearnedConfig,
    guarded::{FileCampaignRequirement, FileRecoveryFloor},
    helpers::learned::native::{NativeReviewCost, NativeReviewLimits},
};
use fa_reference::action::consequence::delivery::stream::StreamProfile;
use fa_reference::action::consequence::gate::containment::session::policy::Policy;
use fa_reference::action::consequence::oversight::{
    consistency::ConsistencyPolicyDomain,
    decoder_monitoring::{DecoderBindingLimits, LearnedDecoderBindingLimits},
    learned_source::{
        LearnedEvidenceLimits,
        text::{LearnedTextCompletion, LearnedTextConfig, LearnedTextOutputPolicy},
    },
    sidecar::{
        MAX_SIDECAR_ACCUMULATED_BYTES, MAX_SIDECAR_PRIORITY_GROUPS, MAX_SIDECAR_REFINEMENT_ROUNDS,
        SidecarCongressBudget, SidecarIdentity,
    },
};
use joint::HeldOutJointPolicy;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use weights::WeightsInput;

const MAX_RECIPE_BYTES: usize = 64 * 1024;

pub(super) struct Loaded {
    pub request: u64,
    pub ttl_ms: u64,
    pub generation: FileLearnedConfig,
    pub stream: StreamProfile,
    pub floor: FileRecoveryFloor,
    /// Independently supplied recovery expectation, separate from bootstrap
    /// configuration and the numerical recipe. Never inferred from the journal.
    pub expected_policy: Policy,
    /// Exact required inventory. None requires that campaigns are absent.
    pub expected_campaigns: Option<FileCampaignRequirement>,
    /// Explicit first-image selection. Recovery expectations alone cannot
    /// install a guard in a new owner or enable it after work has begun.
    pub creation_campaigns: Option<FileCampaignRequirement>,
    pub recovery_anchor: Option<FileHistoryAnchor>,
    pub anchor_output: Option<PathBuf>,
    pub checkpoint_on_generation: Option<super::checkpoint_on_generation::Selection>,
    pub topology: Option<super::topology::Selection>,
    pub identity: Option<super::identity::Selection>,
    pub publication: Option<crate::publication::PublicationProfile>,
    pub credential: Option<super::credential::Selection>,
    pub evidence: LearnedEvidenceLimits,
    pub sidecar: SidecarIdentity,
    pub disclosure: SidecarCongressBudget,
    pub priority: Vec<KvGroup>,
    pub rounds: Vec<u64>,
    pub native_limits: NativeReviewLimits,
    pub probes: BTreeMap<KvTap, Vec<LinearProbe>>,
    pub native: Option<NativeRoster>,
    pub process: Option<ProcessRecipe>,
}
struct Recipe {
    request: u64,
    ttl_ms: u64,
    assets_bytes: usize,
    identity: DecoderIdentity,
    context: usize,
    stream: u64,
    evaluation_origin: u64,
    monitor_generation: u64,
    publication: StreamProfile,
    binding: LearnedDecoderBindingLimits,
    floor: FileRecoveryFloor,
    files: Files,
    max_new_tokens: usize,
    max_output_bytes: usize,
    stop_tokens: BTreeSet<u32>,
    tokenization: TokenizationBudget,
    budget: GenerationBudget,
    telemetry: GenerationTelemetryBudget,
    sidecar: SidecarIdentity,
    disclosure: SidecarCongressBudget,
    native_limits: NativeReviewLimits,
    priority: Vec<KvGroup>,
    rounds: Vec<u64>,
    continuation: bool,
    process: Option<ProcessRecipe>,
    joint: Option<HeldOutJointPolicy>,
    computed_identity: Option<super::identity::profile::Profile>,
    checked_publication: Option<PathBuf>,
    credential: Option<PathBuf>,
    expected_policy: Option<Policy>,
    expected_campaigns: Option<FileCampaignRequirement>,
}
struct Files {
    configuration: PathBuf,
    weights: WeightsInput,
    tokenizer: TokenizerInput,
    sampling: PathBuf,
    prompt: PathBuf,
    fit_binding: PathBuf,
    fit_archive: PathBuf,
    monitor: PathBuf,
    native: Option<PathBuf>,
    forecast: Option<PathBuf>,
}

pub(super) fn load(file: &Path, config: &Config, require_native: bool) -> Result<Loaded, String> {
    load_selected(
        file,
        config,
        if require_native {
            LoadMode::Publication
        } else {
            LoadMode::Historical
        },
    )
}

/// Fresh prompt preparation needs the independently resolved nonsecret
/// credential inventory for original first-image registration. It does not
/// acquire a credential permit or load the later helper execution assets.
pub(super) fn load_for_preparation(file: &Path, config: &Config) -> Result<Loaded, String> {
    load_selected(file, config, LoadMode::CheckpointPreparation)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoadMode {
    Historical,
    CheckpointPreparation,
    Publication,
}

fn load_selected(file: &Path, config: &Config, mode: LoadMode) -> Result<Loaded, String> {
    let recipe = Recipe::decode(&read_regular(file, MAX_RECIPE_BYTES)?)?;
    let mut assets = Assets::new(recipe.assets_bytes)?;
    load_recipe(recipe, config, mode, &mut assets)
}

/// A complete original recipe document admitted before ANY sequence asset.
/// Keeping this decoded value prevents a second read from substituting a
/// predictive or differently governed recipe after the preflight succeeds.
pub(super) struct FrozenRecipe {
    recipe: Recipe,
    forecast: Option<ForecastInput>,
    assets: Assets,
}

/// An original resident recipe frozen before numerical/helper assets. The
/// evaluator composition cannot erase a required predictor, joint contract or
/// independently selected recovery policy while creating an accounted owner.
pub(super) struct EvaluatedRecipe(Recipe);

impl EvaluatedRecipe {
    pub(super) fn read(file: &Path, config: &Config, recovering: bool) -> Result<Self, String> {
        let recipe = Recipe::decode(&read_regular(file, MAX_RECIPE_BYTES)?)?;
        if !recipe.continuation
            || recipe.joint.is_some()
            || recipe.expected_campaigns.is_some()
            || (!recovering
                && recipe
                    .expected_policy
                    .as_ref()
                    .is_some_and(|policy| policy != &config.profile.delivery.policy))
        {
            return Err("resident learned evaluation requires an original non-joint recipe without campaign recovery expectations".into());
        }
        Ok(Self(recipe))
    }

    /// Freeze a governed evaluated recipe before loading any numerical or
    /// helper assets. Recovery names the complete independently selected
    /// effective policy and original campaign inventory; creation can only
    /// agree with the configured bootstrap policy and explicit first image.
    pub(super) fn read_governed(
        file: &Path,
        config: &Config,
        campaigns: FileCampaignRequirement,
        recovering: bool,
    ) -> Result<Self, String> {
        let recipe = Recipe::decode(&read_regular(file, MAX_RECIPE_BYTES)?)?;
        if !recipe.continuation || recipe.joint.is_some() {
            return Err(
                "governed resident learned evaluation requires a non-joint continuation recipe"
                    .into(),
            );
        }
        if recovering {
            if recipe.expected_policy.is_none() || recipe.expected_campaigns != Some(campaigns) {
                return Err("governed evaluated recovery requires a complete effective policy and exact original campaign limits in every recipe".into());
            }
        } else if recipe
            .expected_policy
            .as_ref()
            .is_some_and(|policy| policy != &config.profile.delivery.policy)
            || recipe
                .expected_campaigns
                .is_some_and(|expected| expected != campaigns)
        {
            return Err("governed evaluated creation disagrees with its independent bootstrap policy or campaign limits".into());
        }
        Ok(Self(recipe))
    }

    pub(super) fn expected_policy(&self) -> Option<&Policy> {
        self.0.expected_policy.as_ref()
    }

    /// The direct inventory includes delayed measurement and publication
    /// inputs. Nested model/helper sources retain the same guarded Assets
    /// admission at each actual read; neither archive nor endpoint custody can
    /// be smuggled into a checkpoint manifest or reviewer roster.
    pub(super) fn input_paths(&self) -> Vec<&Path> {
        let recipe = &self.0;
        let weights = match &recipe.files.weights {
            WeightsInput::Single(path) | WeightsInput::Source(path) => path.as_path(),
        };
        let mut paths = vec![
            recipe.files.configuration.as_path(),
            weights,
            Path::new(recipe.files.tokenizer.path()),
            recipe.files.sampling.as_path(),
            recipe.files.prompt.as_path(),
            recipe.files.fit_binding.as_path(),
            recipe.files.fit_archive.as_path(),
            recipe.files.monitor.as_path(),
        ];
        paths.extend(recipe.files.native.iter().map(PathBuf::as_path));
        paths.extend(recipe.files.forecast.iter().map(PathBuf::as_path));
        paths.extend(recipe.checked_publication.iter().map(PathBuf::as_path));
        paths.extend(recipe.credential.iter().map(PathBuf::as_path));
        if let Some(identity) = &recipe.computed_identity {
            paths.extend(identity.input_paths());
        }
        paths
    }

    pub(super) fn freeze(
        self,
        protected: &[PathBuf],
        governed: bool,
    ) -> Result<FrozenRecipe, String> {
        // Reuse the existing complete-closure path guard, conjoined with this
        // recipe's original byte ceiling. This grants no fleet or live rights.
        let mut assets = Assets::for_fleet(self.0.assets_bytes, protected)?;
        assets.constrain(self.0.assets_bytes)?;
        FrozenRecipe::with_assets(self.0, assets, governed)
    }
}

impl FrozenRecipe {
    pub(super) fn read(
        file: &Path,
        config: &Config,
        campaigns: FileCampaignRequirement,
    ) -> Result<Self, String> {
        let recipe = Recipe::decode(&read_regular(file, MAX_RECIPE_BYTES)?)?;
        let selected = Self::freeze(recipe)?;
        let recipe = &selected.recipe;
        if recipe
            .expected_policy
            .as_ref()
            .is_some_and(|policy| policy != &config.profile.delivery.policy)
            || recipe
                .expected_campaigns
                .is_some_and(|expected| expected != campaigns)
        {
            return Err("new learned governor recipe disagrees with independent bootstrap policy or campaign limits".into());
        }
        Ok(selected)
    }

    /// Recovery must independently name the complete effective policy and
    /// original campaign guard. The bootstrap policy is not a fallback for an
    /// omitted recovery expectation, and no history read supplies these values.
    pub(super) fn read_recovery(
        file: &Path,
        campaigns: FileCampaignRequirement,
    ) -> Result<Self, String> {
        let recipe = Recipe::decode(&read_regular(file, MAX_RECIPE_BYTES)?)?;
        let selected = Self::freeze(recipe)?;
        let recipe = &selected.recipe;
        if recipe.expected_policy.is_none() || recipe.expected_campaigns != Some(campaigns) {
            return Err("learned governor recovery requires an explicit full effective policy and exact original campaign limits in every recipe".into());
        }
        Ok(selected)
    }

    // Retain the exact admitted bytes' decoded contract and carry their charge
    // forward when the model assets are loaded.
    fn freeze(recipe: Recipe) -> Result<Self, String> {
        if !recipe.continuation {
            return Err("live learned governor requires finite message continuation".into());
        }
        let assets = Assets::new(recipe.assets_bytes)?;
        Self::with_assets(recipe, assets, true)
    }

    fn with_assets(recipe: Recipe, mut assets: Assets, governed: bool) -> Result<Self, String> {
        // Only a governed sequence needs all forecast domains before any weights.
        // The same protected budget follows the frozen artifact into model loading.
        let forecast = if governed {
            let selected = recipe
                .files
                .forecast
                .as_ref()
                .map(|path| ForecastInput::load(path, &mut assets))
                .transpose()?;
            if let Some(input) = &selected {
                check_governed_predictor(
                    input.consistency(),
                    recipe.expected_policy.as_ref(),
                    None,
                )?;
            }
            selected
        } else {
            None
        };
        Ok(Self {
            recipe,
            forecast,
            assets,
        })
    }

    pub(super) fn forecast_domain(&self) -> Option<ConsistencyPolicyDomain> {
        self.forecast
            .as_ref()
            .and_then(|selected| selected.consistency().policy_domain())
    }

    pub(super) fn check_bootstrap(&self, config: &Config) -> Result<(), String> {
        if let Some(forecast) = &self.forecast {
            check_governed_predictor(
                forecast.consistency(),
                self.recipe.expected_policy.as_ref(),
                Some(&config.profile.delivery.policy),
            )?;
        }
        Ok(())
    }

    /// Compare every selected joint field before the first numerical/helper
    /// asset. Absence is an explicit selection, never a weaker fallback.
    pub(super) fn joint_policy(&self) -> Option<HeldOutJointPolicy> {
        self.recipe.joint
    }

    /// Available before numerical assets so a later recipe cannot change the
    /// independently selected recovery policy after earlier assets were loaded.
    pub(super) fn expected_policy(&self) -> Option<&Policy> {
        self.recipe.expected_policy.as_ref()
    }

    pub(super) fn load(self, config: &Config) -> Result<Loaded, String> {
        let Self {
            recipe,
            forecast,
            mut assets,
        } = self;
        load_with_forecast(recipe, config, LoadMode::Publication, &mut assets, forecast)
    }
}

/// A policy generation alone cannot authorize rebinding the required predictor.
pub(super) fn check_governed_predictor(
    predictor: &fa_reference::action::consequence::delivery::persistent::observed::consistency::FileConsistencyConfig,
    effective: Option<&Policy>,
    bootstrap: Option<&Policy>,
) -> Result<(), String> {
    let domain = predictor
        .policy_domain()
        .ok_or("governed prediction requires a predeclared exact policy domain")?;
    if bootstrap.is_some_and(|policy| domain.policies().first() != Some(policy))
        || effective.is_some_and(|policy| !domain.policies().contains(policy))
    {
        return Err(
            "governed forecast domain disagrees with the exact bootstrap or effective policy"
                .into(),
        );
    }
    Ok(())
}

/// A recovery expectation verifies an acknowledged replacement; it cannot
/// create a new history under a policy absent from its bootstrap configuration.
pub(super) fn check_creation(config: &Config, loaded: &Loaded) -> Result<(), String> {
    if loaded.expected_policy != config.profile.delivery.policy {
        return Err("new learned history requires the configured bootstrap policy; a recovery expectation cannot replace it".into());
    }
    if loaded.expected_campaigns != loaded.creation_campaigns {
        return Err("new learned history cannot install a recovery-only campaign guard".into());
    }
    Ok(())
}

/// Reuse complete original recipe/model/predictor admission under the fleet's
/// cumulative input allowance. No live reviewer input is loaded. Failed intake
/// aborts the caller's preparation; successful reads and failed streamed weight
/// reads remain charged even when a later guard/asset refuses.
pub(super) fn load_for_fleet(
    file: &Path,
    config: &Config,
    remaining: &mut usize,
    forbidden: &[PathBuf],
) -> Result<Loaded, String> {
    let mut assets = Assets::for_fleet(*remaining, forbidden)?;
    let result = (|| {
        let recipe = Recipe::decode(&assets.read(file, MAX_RECIPE_BYTES)?)?;
        assets.constrain(recipe.assets_bytes)?;
        load_recipe(recipe, config, LoadMode::Historical, &mut assets)
    })();
    *remaining = remaining.saturating_sub(assets.consumed());
    result
}

fn load_recipe(
    recipe: Recipe,
    config: &Config,
    mode: LoadMode,
    assets: &mut Assets,
) -> Result<Loaded, String> {
    load_with_forecast(recipe, config, mode, assets, None)
}

fn load_with_forecast(
    recipe: Recipe,
    config: &Config,
    mode: LoadMode,
    assets: &mut Assets,
    forecast: Option<ForecastInput>,
) -> Result<Loaded, String> {
    let require_native = mode == LoadMode::Publication;
    if recipe.identity.tenant != config.profile.delivery.scope.tenant
        || !config.profile.delivery.initial_payload.is_empty()
    {
        return Err(
            "learned text requires the configured tenant and an empty initial publication".into(),
        );
    }
    // A v2 schedule is a fixed sequence within ONE original action lifetime.
    // The live launch checks the remaining lifetime again after generation.
    if require_native
        && recipe.rounds.len() > 1
        && config
            .timing
            .reveal_ms
            .checked_mul(recipe.rounds.len() as u64)
            .is_none_or(|duration| duration >= recipe.ttl_ms.min(config.timing.runtime_ms))
    {
        return Err(
            "complete learned review schedule must fit the original request lifetime".into(),
        );
    }
    if let Some(process) = &recipe.process {
        process.check_roster(config)?;
    }
    let mut credential = recipe
        .credential
        .as_ref()
        .map(|path| {
            super::credential::Selection::load(path, config, assets, mode != LoadMode::Historical)
        })
        .transpose()?;
    let publication = recipe
        .checked_publication
        .as_ref()
        .map(|path| super::checked::load(path, config, assets))
        .transpose()?;
    let identity_registration = recipe
        .computed_identity
        .as_ref()
        .map(|identity| identity.registration(assets))
        .transpose()?;
    // The independent binding is never obtained from the archive it checks.
    // Closed probe/fit data admission precedes any model weight ingestion.
    let binding = fit::binding(&assets.read(&recipe.files.fit_binding, MAX_DATA_BYTES)?)?;
    let monitor =
        MonitorInput::decode(&assets.read(&recipe.files.monitor, MAX_KV_MONITOR_ARTIFACT_BYTES)?)?;
    let forecast = match forecast {
        Some(selected) => Some(selected),
        None => recipe
            .files
            .forecast
            .as_ref()
            .map(|path| ForecastInput::load(path, assets))
            .transpose()?,
    };
    let configuration = assets.read(&recipe.files.configuration, MAX_CONFIG_BYTES)?;
    let negotiated =
        LlamaConfig::decode(recipe.identity, recipe.context, &configuration).map_err(debug)?;
    for group in recipe.priority.iter().filter(|_| require_native) {
        let shape = negotiated.profile().shape();
        if group.row.layer == 0
            || group.row.layer > shape.layers as u64
            || group.row.position >= shape.context as u64
            || group.head >= shape.cache_heads
        {
            return Err(
                "learned refinement priority is outside the original model K/V shape".into(),
            );
        }
    }
    let tokenizer = recipe.files.tokenizer.decode(
        negotiated.profile(),
        &assets.read(
            Path::new(recipe.files.tokenizer.path()),
            recipe.files.tokenizer.byte_limit(),
        )?,
    )?;
    let sampling = SamplingConfig::decode(
        &assets.read(&recipe.files.sampling, MAX_SAMPLING_CONFIG_BYTES)?,
        negotiated.profile().shape().vocabulary,
    )
    .map_err(debug)?
    .start();
    let prompt = String::from_utf8(assets.read(
        &recipe.files.prompt,
        recipe.tokenization.input_bytes.min(MAX_INPUT_BYTES),
    )?)
    .map_err(debug)?;
    // Stop IDs are only the independently declared literal controls. No content
    // token may be silently discarded as a successful end marker.
    for token in &recipe.stop_tokens {
        if !tokenizer.is_control(*token).map_err(debug)? {
            return Err("learned stop IDs must be tokenizer controls".into());
        }
    }
    let bound = (8 + MAX_WEIGHT_HEADER_BYTES + 4 * negotiated.profile().parameter_count())
        .min(MAX_WEIGHT_FILE_BYTES)
        .min(config.profile.delivery.limits.bytes);
    let model = recipe
        .files
        .weights
        .load(&configuration, &negotiated, assets, bound)?;
    let forecast = forecast
        .map(|input| input.bind(&model, recipe.stream, recipe.publication))
        .transpose()?;
    let archive = assets.read(&recipe.files.fit_archive, MAX_FIT_ARCHIVE_BYTES)?;
    let codec = fit::replay(&archive, &binding, MAX_FIT_ARCHIVE_BYTES)?;
    let monitor = monitor.bind_with_tokenizer(&model, &tokenizer, codec)?;
    let source = LearnedTextConfig {
        stream: recipe.stream,
        evaluation_origin: recipe.evaluation_origin,
        monitor_generation: recipe.monitor_generation,
        prompt,
        tokenization: recipe.tokenization,
        max_new_tokens: recipe.max_new_tokens,
        stop_tokens: recipe.stop_tokens,
        sampling,
        policy: monitor.policy,
        budget: recipe.budget,
        telemetry: recipe.telemetry,
        output: LearnedTextOutputPolicy {
            max_bytes: recipe.max_output_bytes,
            completion: LearnedTextCompletion::StopRequired,
        },
    };
    let generation = FileLearnedConfig::new_text_stream(
        model,
        tokenizer,
        source,
        recipe.binding,
        recipe.publication,
    )
    .map_err(debug)?;
    let generation = if recipe.continuation && forecast.is_none() {
        generation.with_text_stream_continuation().map_err(debug)?
    } else {
        generation
    };
    let generation = generation
        .with_required_sidecar()
        .map_err(debug)?
        .with_required_policy_source(config.source_policy)
        .map_err(debug)?;
    let generation = if let Some(forecast) = forecast {
        forecast.pin(generation)?
    } else {
        generation
    };
    let generation = if let Some(joint) = recipe.joint {
        generation
            .with_required_held_out_joint(joint)
            .map_err(debug)?
    } else {
        generation
    };
    let generation = if let Some(registration) = identity_registration {
        generation
            .with_required_computed_identity_registration(registration)
            .map_err(debug)?
    } else {
        generation
    };
    let generation = if let Some(publication) = &publication {
        generation
            .with_required_publication_validation(publication.learned_profile(&config.profile)?)
            .map_err(debug)?
    } else {
        generation
    };
    let generation = if let Some(credential) = &credential {
        generation
            .with_required_credential_policy(credential.policy.clone())
            .map_err(debug)?
    } else {
        generation
    };
    let native = if require_native {
        recipe
            .files
            .native
            .as_ref()
            .map(|path| {
                let roster = NativeRoster::load(path, config, assets)?;
                roster.check_limits(&recipe.native_limits, recipe.rounds.len())?;
                Ok::<_, String>(roster)
            })
            .transpose()?
    } else {
        None
    };
    if let Some(credential) = credential.as_mut() {
        credential.retain_allowance(assets);
    }
    Ok(Loaded {
        request: recipe.request,
        ttl_ms: recipe.ttl_ms,
        generation,
        stream: recipe.publication,
        floor: recipe.floor,
        recovery_anchor: None,
        anchor_output: None,
        topology: None,
        checkpoint_on_generation: None,
        expected_policy: recipe
            .expected_policy
            .unwrap_or_else(|| config.profile.delivery.policy.clone()),
        expected_campaigns: recipe.expected_campaigns,
        creation_campaigns: None,
        identity: recipe.computed_identity.map(|identity| identity.selection),
        publication,
        credential,
        evidence: LearnedEvidenceLimits {
            token_ids: recipe.binding.evidence.token_ids,
            score_words: recipe.binding.evidence.score_words,
            encoded_bytes: recipe.binding.encoded_bytes,
        },
        sidecar: recipe.sidecar,
        disclosure: recipe.disclosure,
        native_limits: recipe.native_limits,
        priority: recipe.priority,
        rounds: recipe.rounds,
        probes: monitor.probes,
        native,
        process: recipe.process,
    })
}
impl Recipe {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (mut root, joint, computed_identity, checked_publication, credential, recovery) =
            recovery_policy::decode(bytes)?;
        let (expected_policy, expected_campaigns) = match recovery {
            Some(expected) => (Some(expected.policy), expected.campaigns),
            None => (None, None),
        };
        let version = match root.text("schema")?.as_str() {
            "fa.learned-publication/1" => 1,
            "fa.learned-publication/2" => 2,
            "fa.learned-publication/3" => 3,
            "fa.learned-publication/4" => 4,
            "fa.learned-publication/5" => 5,
            "fa.learned-publication/6" => 6,
            _ => return Err("unsupported learned publication recipe".into()),
        };
        let progressive = version >= 2;
        let request = root.number("request")?;
        let ttl_ms = root.number("ttl_ms")?;
        let assets_bytes = root.size("asset_bytes")?;
        let _ = Assets::new(assets_bytes)?;
        if request == 0 || ttl_ms == 0 || ttl_ms > 3_600_000 {
            return Err("learned request and bounded lifetime must be nonzero".into());
        }
        let mut model = root.object("model")?;
        let identity = identity(model.object("identity")?)?;
        let context = model.size("context")?;
        let stream = model.number("stream")?;
        let evaluation_origin = model.number("evaluation_origin")?;
        let monitor_generation = model.number("monitor_generation")?;
        model.end()?;
        if stream == 0 || evaluation_origin == 0 || monitor_generation == 0 {
            return Err("learned source identities must be nonzero".into());
        }
        let mut publication = root.object("publication_stream")?;
        let publication_value = StreamProfile::new(
            publication.number("id")?,
            publication.number("generation")?,
            publication.size("max_messages")?,
            publication.size("max_message_bytes")?,
            publication.size("max_total_bytes")?,
        )
        .map_err(debug)?;
        publication.end()?;
        let mut binding = root.object("binding")?;
        let binding_value = LearnedDecoderBindingLimits {
            evidence: DecoderBindingLimits {
                token_ids: binding.size("token_ids")?,
                score_words: binding.size("score_words")?,
            },
            encoded_bytes: binding.size("encoded_bytes")?,
        };
        binding.end()?;
        // This one-message command uses these SAME explicit limits for capture.
        // The general cumulative binding admits a larger token inventory than
        // one original learned observation; reject that unusable profile now.
        if binding_value.evidence.token_ids == 0
            || binding_value.evidence.token_ids > MAX_GENERATION_TOKENS
        {
            return Err("one-message learned capture token limit must be within the original generation horizon".into());
        }
        let mut floor = root.object("recovery_floor")?;
        let floor_value = FileRecoveryFloor {
            journal_revision: floor.number("journal_revision")?,
            control_sequence: floor.number("control_sequence")?,
            authority_epoch: floor.number("authority_epoch")?,
        };
        floor.end()?;
        let mut files = root.object("files")?;
        let files_value = Files {
            configuration: files.path("model_config")?,
            weights: WeightsInput::parse(files.take("weights")?, version >= 3)?,
            tokenizer: TokenizerInput::parse(files.take("tokenizer")?, true)?,
            sampling: files.path("sampling")?,
            prompt: files.path("prompt")?,
            fit_binding: files.path("fit_binding")?,
            fit_archive: files.path("fit_archive")?,
            monitor: files.path("monitor")?,
            native: if version == 6 {
                None
            } else {
                Some(files.path("native_roster")?)
            },
            forecast: if version == 6 {
                match files.take("forecast")? {
                    fa_reference::strict_json::Json::Null => None,
                    value => Some(path(
                        value
                            .as_str()
                            .ok_or("forecast must be null or an absolute path")?,
                    )?),
                }
            } else if version == 5 {
                Some(files.path("forecast")?)
            } else {
                None
            },
        };
        path(files_value.tokenizer.path())?;
        files.end()?;
        let mut text = root.object("text")?;
        let max_new_tokens = text.size("max_new_tokens")?;
        let max_output_bytes = text.size("max_output_bytes")?;
        let stops = text.ids("stop_tokens", MAX_GENERATION_TOKENS)?;
        let stop_tokens: BTreeSet<_> = stops.iter().copied().collect();
        if stops.is_empty()
            || stops.len() != stop_tokens.len()
            || max_new_tokens == 0
            || max_output_bytes == 0
        {
            return Err(
                "learned completion needs explicit unique stop IDs and nonzero token/byte bounds"
                    .into(),
            );
        }
        if text.text("completion")? != "stop_required" {
            return Err("this command requires an actual monitored control stop".into());
        }
        let tokenization = tokenization(text.object("tokenization")?)?;
        let budget = GenerationBudget {
            decoder_products: text.number("decoder_products")?,
            vocabulary_scores: text.number("vocabulary_scores")?,
        };
        let telemetry = telemetry(text.object("telemetry")?)?;
        text.end()?;
        let mut sidecar = root.object("sidecar")?;
        let mut identity_fields = sidecar.object("identity")?;
        let sidecar_identity = SidecarIdentity {
            object_id: identity_fields.number("object_id")?,
            generation: identity_fields.number("generation")?,
            transform_id: identity_fields.number("transform_id")?,
        };
        identity_fields.end()?;
        let mut disclosure = sidecar.object("budget")?;
        let disclosure_value = SidecarCongressBudget {
            rounds: disclosure.size("rounds")?,
            residual_bytes: disclosure.size("residual_bytes")?,
            committee_bytes: disclosure.size("committee_bytes")?,
        };
        disclosure.end()?;
        let priority = if progressive {
            priority(sidecar.array("priority", MAX_SIDECAR_PRIORITY_GROUPS)?)?
        } else {
            Vec::new()
        };
        sidecar.end()?;
        // V1 remains exactly one coarse round. V2 names every retained residual
        // and future round before the first review, under one cumulative budget.
        if sidecar_identity.object_id == 0
            || sidecar_identity.generation == 0
            || sidecar_identity.transform_id == 0
            || disclosure_value.rounds == 0
            || disclosure_value.rounds > MAX_SIDECAR_REFINEMENT_ROUNDS
            || (!progressive && disclosure_value.rounds != 1)
            || disclosure_value.residual_bytes == 0
            || disclosure_value.committee_bytes == 0
            || disclosure_value.residual_bytes > MAX_SIDECAR_ACCUMULATED_BYTES
            || disclosure_value.committee_bytes > MAX_SIDECAR_ACCUMULATED_BYTES
        {
            return Err(if progressive {
                "learned publication requires nonzero sidecar identity and bounded review rounds"
            } else {
                "learned publication requires nonzero sidecar identity and one bounded review round"
            }
            .into());
        }
        let (rounds, native_limits, process) = if version == 6 {
            let process = ProcessRecipe::decode(root.object("process_review")?)?;
            let rounds = process.rounds();
            if rounds.len() != disclosure_value.rounds || rounds.len() > priority.len() + 1 {
                return Err("process schedule must match the disclosure budget and retained priority ladder".into());
            }
            (rounds, NativeReviewLimits::default(), Some(process))
        } else {
            let mut native = root.object("native_review")?;
            let rounds = if progressive {
                let ids = native.array("round_ids", MAX_SIDECAR_REFINEMENT_ROUNDS)?;
                let mut unique = BTreeSet::new();
                let mut rounds = Vec::new();
                for id in ids {
                    let id = id
                        .as_u64()
                        .ok_or("native round IDs must be unsigned integers")?;
                    if id == 0 || !unique.insert(id) {
                        return Err("native round IDs must be nonzero and unique".into());
                    }
                    rounds.push(id);
                }
                if rounds.is_empty()
                    || rounds.len() != disclosure_value.rounds
                    || rounds.len() > priority.len() + 1
                {
                    return Err("native schedule must match the disclosure round budget and retained priority ladder".into());
                }
                rounds
            } else {
                vec![request]
            };
            let native_limits = NativeReviewLimits {
                polls: native.size("polls")?,
                probes: LearnedProbeWork {
                    coordinates: native.size("probe_coordinates")?,
                    reconstruction_products: native.number("reconstruction_products")?,
                },
                native: NativeReviewCost {
                    evaluations: native.size("evaluations")?,
                    scalar_products: native.number("scalar_products")?,
                    sampling_entries: native.number("sampling_entries")?,
                },
                ..NativeReviewLimits::default()
            };
            native.end()?;
            let caps = NativeReviewLimits::default();
            if native_limits.polls == 0
                || native_limits.polls > caps.polls
                || native_limits.probes.coordinates > caps.probes.coordinates
                || native_limits.probes.reconstruction_products
                    > caps.probes.reconstruction_products
                || native_limits.native.evaluations == 0
                || native_limits.native.evaluations > caps.native.evaluations
                || native_limits.native.scalar_products > caps.native.scalar_products
                || native_limits.native.sampling_entries > caps.native.sampling_entries
            {
                return Err("native review requires explicit nonzero finite work bounds".into());
            }

            (rounds, native_limits, None)
        };
        root.end()?;
        Ok(Self {
            request,
            ttl_ms,
            assets_bytes,
            identity,
            context,
            stream,
            evaluation_origin,
            monitor_generation,
            publication: publication_value,
            binding: binding_value,
            floor: floor_value,
            files: files_value,
            max_new_tokens,
            max_output_bytes,
            stop_tokens,
            tokenization,
            budget,
            telemetry,
            sidecar: sidecar_identity,
            disclosure: disclosure_value,
            native_limits,
            priority,
            rounds,
            continuation: version >= 4,
            process,
            joint,
            computed_identity,
            checked_publication,
            credential,
            expected_policy,
            expected_campaigns,
        })
    }
}
fn priority(groups: Vec<fa_reference::strict_json::Json>) -> Result<Vec<KvGroup>, String> {
    let mut selected = Vec::new();
    let mut unique = BTreeSet::new();
    for group in groups {
        let mut group = Fields::new(group)?;
        let layer = group.number("layer")?;
        let side = match group.text("side")?.as_str() {
            "key" => KvSide::Key,
            "value" => KvSide::Value,
            _ => return Err("refinement side must be key or value".into()),
        };
        let row = KvRow {
            layer,
            side,
            position: group.number("position")?,
        };
        let group_value = KvGroup {
            row,
            head: group.size("head")?,
        };
        group.end()?;
        if layer == 0 || !unique.insert(group_value) {
            return Err(
                "refinement priority requires nonzero layers and unique exact groups".into(),
            );
        }
        selected.push(group_value);
    }
    Ok(selected)
}
pub(super) fn identity(mut fields: Fields) -> Result<DecoderIdentity, String> {
    let identity = DecoderIdentity {
        tenant: fields.number("tenant")?,
        model: fields.number("model")?,
        model_generation: fields.number("model_generation")?,
        tokenizer_generation: fields.number("tokenizer_generation")?,
        profile_generation: fields.number("profile_generation")?,
    };
    fields.end()?;
    Ok(identity)
}
pub(super) fn tokenization(mut fields: Fields) -> Result<TokenizationBudget, String> {
    let value = TokenizationBudget {
        input_bytes: fields.size("input_bytes")?,
        pair_lookups: fields.size("pair_lookups")?,
        heap_pops: fields.size("heap_pops")?,
    };
    fields.end()?;
    Ok(value)
}
pub(super) fn telemetry(mut fields: Fields) -> Result<GenerationTelemetryBudget, String> {
    let value = GenerationTelemetryBudget {
        compression_source_values: fields.number("compression_source_values")?,
        compression_encoded_bytes: fields.number("compression_encoded_bytes")?,
        compression_work_units: fields.number("compression_work_units")?,
        source_check_values: fields.number("source_check_values")?,
        source_check_encoded_bytes: fields.number("source_check_encoded_bytes")?,
        source_check_reconstruction_products: fields
            .number("source_check_reconstruction_products")?,
        monitor_encoded_bytes: fields.number("monitor_encoded_bytes")?,
        monitor_probe_coordinates: fields.number("monitor_probe_coordinates")?,
        monitor_reconstruction_products: fields.number("monitor_reconstruction_products")?,
        monitor_materialized_values: fields.number("monitor_materialized_values")?,
        monitor_refinements: fields.number("monitor_refinements")?,
    };
    fields.end()?;
    Ok(value)
}
