//! Record the final disposition of a native Unknown attempt under its original recovery contract.
#[path = "abandonment/requirements.rs"]
mod requirements;
#[path = "abandonment/unmediated.rs"]
mod unmediated;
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

const USAGE: &str = "usage: supervise_publication abandon-unknown CONFIG REQUEST_JSON --native-text RECIPE [--topology-profile V2_PROFILE] [--recovery-requirements REQUIREMENTS] --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--publication-profile PROFILE] [--andon PROFILE --evaluation-recovery FLOORS]";

fn options(args: &[String]) -> Result<BTreeMap<&str, &Path>, String> {
    if !(9..=19).contains(&args.len())
        || args.len() % 2 != 1
        || args[0] != "abandon-unknown"
        || args[1..3]
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut options = BTreeMap::new();
    for pair in args[3..].as_chunks::<2>().0 {
        if !matches!(
            pair[0].as_str(),
            "--native-text"
                | "--topology-profile"
                | "--recovery-requirements"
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
    let topology = options
        .get("--topology-profile")
        .map(|path| {
            let selection = Selection::read(path)?;
            if !selection.checkpoint_selected() {
                return Err(USAGE.to_owned());
            }
            let destination = selection.acknowledged_output().ok_or(USAGE)?;
            protect(destination)?;
            for input in selection.input_paths() {
                protect(input)?;
            }
            let output = AcknowledgedOutput::admit(&config, destination)?;
            Ok::<_, String>((selection, output))
        })
        .transpose()?;
    let publication = options
        .get("--publication-profile")
        .copied()
        .map(PublicationProfile::read)
        .transpose()?;
    if let Some(profile) = &publication {
        if options.contains_key("--andon") {
            profile.check_native_evaluation()?;
        }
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
    let topology = topology
        .map(|(selection, output)| {
            let history = selection.history(&config, &mut checkpoint)?;
            let saved = history.checkpoint().ok_or(USAGE)?;
            history.minimum(anchor, saved.minimum())?;
            let identity = fs::canonicalize(&config.store).map_err(debug)?;
            Ok::<_, String>((history, output, identity))
        })
        .transpose()?;
    let governance = options
        .get("--recovery-requirements")
        .map(|path| requirements::read(path, &config))
        .transpose()?;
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
    checkpoint()?;
    // An interrupted export can leave exactly one matching abandonment after
    // the old pair. The native finalizer validates its complete event identity.
    let result = if let Some((history, _, _)) = &topology {
        let saved = history.checkpoint().ok_or(USAGE)?;
        let inventory = governance
            .as_ref()
            .map(|selection| selection.requirements(&config, &inputs));
        if let Some((settings, floors)) = &accounting {
            let run = floors.begin_mediated_with_inventory(
                settings,
                &config,
                &inputs,
                selected,
                history,
                anchor,
                inventory.as_ref(),
            )?;
            finish_replay(
                run,
                &mut checkpoint,
                FileMediatedAndonGeneratedSourceRecovery::progress,
                FileMediatedAndonGeneratedSourceRecovery::advance,
                |run| run.finish_abandoned_with_checkpoint(request, saved),
            )
        } else {
            let run = topology::begin_original_with_inventory(
                &config, &inputs, selected, history, anchor, inventory,
            )?;
            finish_replay(
                run,
                &mut checkpoint,
                FileMediatedGeneratedSourceRecovery::progress,
                FileMediatedGeneratedSourceRecovery::advance,
                |run| run.finish_abandoned_with_checkpoint(request, saved),
            )
        }
    } else {
        unmediated::finish(
            &config,
            &inputs,
            selected,
            anchor,
            governance.as_ref(),
            accounting.as_ref(),
            request,
            &mut checkpoint,
        )
    }
    .map_err(|e| {
        format!("native abandonment unconfirmed: {e}; retain the input archives for exact retry")
    })?;
    let retained_history =
        custody.finish_capture(Ok(Some(result.history_anchor().clone())), Ok(()));
    let retained_source = topology.as_ref().map(|(history, output, identity)| {
        history
            .checkpoint()
            .ok_or_else(|| USAGE.to_owned())?
            .after_abandoned_history(&config.profile, identity, &result)
            .map_err(debug)
            .and_then(|next| output.retain(&next))
    });
    let reported = report_generated(
        &result,
        "fa.native-abandon-unknown-result/1",
        retained_history.is_ok(),
        retained_source.as_ref().map(Result::is_ok),
        out,
    );
    let retention = combine(retained_history, retained_source.unwrap_or(Ok(())));
    combine(combine(retention, reported), checkpoint()).map_err(|e| format!(
        "native abandonment acknowledged at revision {}: {e}; the charge remains; retry only the original request", result.snapshot().revision))
}
