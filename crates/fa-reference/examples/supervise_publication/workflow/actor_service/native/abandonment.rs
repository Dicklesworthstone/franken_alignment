//! Consume one existing Unknown liability under its original native topology
//! and optional Andon contract. The sole durable change is the disposition.
use super::super::andon_settings;
use super::{
    Config, PublicationProfile, anchors, bootstrap, debug,
    evaluation::recovery::Requirements,
    historical_input::{ProtectedInput, finish_replay},
    recipe, topology,
};
use crate::{
    recover_stop::guarded::abandonment::{read_request, report_generated},
    workflow::continuation::{
        checkpoint::{AcknowledgedOutput, combine},
        guarded::mediated::profile::Selection,
    },
};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery,
    mediated::generated::FileMediatedGeneratedSourceRecovery,
};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

const USAGE: &str = "usage: supervise_publication abandon-unknown CONFIG REQUEST_JSON --native-text RECIPE --topology-profile V2_PROFILE --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--publication-profile PROFILE] [--andon PROFILE --evaluation-recovery FLOORS]";

fn options(args: &[String]) -> Result<BTreeMap<&str, &Path>, String> {
    if !(11..=17).contains(&args.len())
        || args.len() % 2 != 1
        || args[0] != "abandon-unknown"
        || args[1..3]
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut options = BTreeMap::new();
    for pair in args[3..].chunks_exact(2) {
        if !matches!(
            pair[0].as_str(),
            "--native-text"
                | "--topology-profile"
                | "--history-anchor"
                | "--retain-history-anchor"
                | "--publication-profile"
                | "--andon"
                | "--evaluation-recovery"
        ) || pair[1].is_empty()
            || pair[1].starts_with("--")
            || options
                .insert(pair[0].as_str(), Path::new(&pair[1]))
                .is_some()
        {
            return Err(USAGE.into());
        }
    }
    if ![
        "--native-text",
        "--topology-profile",
        "--history-anchor",
        "--retain-history-anchor",
    ]
    .iter()
    .all(|key| options.contains_key(key))
        || options.contains_key("--andon") != options.contains_key("--evaluation-recovery")
    {
        return Err(USAGE.into());
    }
    Ok(options)
}

pub(crate) fn command(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let started = Instant::now();
    let options = options(args)?;
    let config = Config::read(Path::new(&args[1]))?;
    let deadline = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || {
        if started.elapsed() < deadline {
            Ok(())
        } else {
            Err("native abandonment deadline reached".to_owned())
        }
    };
    checkpoint()?;
    let mut protected = vec![
        ProtectedInput::resolve(&config.store)?,
        ProtectedInput::resolve(config.source.path())?,
    ];
    let mut protect = |path: &Path| -> Result<(), String> {
        ProtectedInput::check(&protected, path)?;
        protected.push(ProtectedInput::resolve(path)?);
        Ok(())
    };
    protect(Path::new(&args[1]))?;
    protect(Path::new(&args[2]))?;
    for (&name, &path) in &options {
        if name != "--native-text" {
            protect(path)?;
        }
    }
    let topology = Selection::read(options["--topology-profile"])?;
    if !topology.checkpoint_selected() {
        return Err(USAGE.into());
    }
    let destination = topology.acknowledged_output().ok_or(USAGE)?;
    protect(destination)?;
    for path in topology.input_paths() {
        protect(path)?;
    }
    let source_output = AcknowledgedOutput::admit(&config, destination)?;
    let publication = options
        .get("--publication-profile")
        .copied()
        .map(PublicationProfile::read)
        .transpose()?;
    if let Some(profile) = &publication {
        profile.simple_limits()?;
        for path in profile.input_paths() {
            protect(path)?;
        }
    }
    let recipe_path = options["--native-text"];
    ProtectedInput::check(&protected, recipe_path)?;
    let request = read_request(Path::new(&args[2]))?;
    let custody = anchors::Options::from_paths(
        Some(options["--history-anchor"].display().to_string()),
        Some(options["--retain-history-anchor"].display().to_string()),
    )?
    .admit(&config, true)?
    .ok_or(USAGE)?;
    let anchor = custody.input().ok_or(USAGE)?;
    let history = topology.history(&config, &mut checkpoint)?;
    let saved = history.checkpoint().ok_or(USAGE)?;
    history.minimum(anchor, saved.minimum())?;
    let accounting = match (options.get("--andon"), options.get("--evaluation-recovery")) {
        (Some(path), Some(floors)) => Some((
            andon_settings::Settings::read(path)?,
            Requirements::read(floors)?,
        )),
        _ => None,
    };
    checkpoint()?;
    let inputs = recipe::load_with_path_check(
        recipe_path,
        config.profile.delivery.scope.tenant,
        config.profile.delivery.limits.bytes,
        |path| ProtectedInput::check(&protected, path),
    )?;
    let selected = bootstrap::selection(&config, &inputs, publication.as_ref())?;
    let identity = fs::canonicalize(&config.store).map_err(debug)?;
    checkpoint()?;
    // An interrupted export can leave exactly one matching abandonment after
    // the old pair. The native finalizer validates its complete event identity.
    let result = if let Some((settings, floors)) = accounting {
        let run = floors.begin_mediated(&settings, &config, &inputs, selected, &history, anchor)?;
        finish_replay(
            run,
            &mut checkpoint,
            FileMediatedAndonGeneratedSourceRecovery::progress,
            FileMediatedAndonGeneratedSourceRecovery::advance,
            |run| run.finish_abandoned_with_checkpoint(request, saved),
        )
    } else {
        let run = topology::begin_original(&config, &inputs, selected, &history, anchor)?;
        finish_replay(
            run,
            &mut checkpoint,
            FileMediatedGeneratedSourceRecovery::progress,
            FileMediatedGeneratedSourceRecovery::advance,
            |run| run.finish_abandoned_with_checkpoint(request, saved),
        )
    }
    .map_err(|e| {
        format!("native abandonment unconfirmed: {e}; retain the input archives for exact retry")
    })?;
    let retained_history =
        custody.finish_capture(Ok(Some(result.history_anchor().clone())), Ok(()));
    let retained_source = saved
        .after_abandoned_history(&config.profile, &identity, &result)
        .map_err(debug)
        .and_then(|next| source_output.retain(&next));
    let reported = report_generated(
        &result,
        "fa.native-abandon-unknown-result/1",
        retained_history.is_ok(),
        Some(retained_source.is_ok()),
        out,
    );
    let retention = combine(retained_history, retained_source);
    combine(combine(retention, reported), checkpoint()).map_err(|e| format!(
        "native abandonment acknowledged at revision {}: {e}; the charge remains; retry only the original request", result.snapshot().revision))
}
