//! Export original full-input and policy replay capsules after anchored replay.
//! This never recovers an owner, refreshes evidence, or creates execution authority.
#[path = "review_export/learning.rs"]
pub(crate) mod learning;
use crate::config::{Config, debug, read_regular};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight,
    guarded::anchored::{FileHistoryAnchor, MAX_HISTORY_ANCHOR_BYTES},
    replay::{FileReviewCompletion, FileReviewReplayCursor, FileReviewReplayStatus, portable},
};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

const USAGE: &str =
    "export-review CONFIG ROUND HISTORY_ANCHOR NEW_DIRECTORY [--learned-recipe RECIPE]";

struct Arguments<'a> {
    config: &'a Path,
    round: u64,
    anchor: &'a Path,
    destination: &'a Path,
    recipe: Option<&'a Path>,
}

impl<'a> Arguments<'a> {
    fn parse(args: &'a [String]) -> Result<Self, String> {
        if !matches!(args.len(), 5 | 7)
            || args[0] != "export-review"
            || args[1..5]
                .iter()
                .any(|arg| arg.is_empty() || arg.starts_with("--"))
            || (args.len() == 7
                && (args[5] != "--learned-recipe"
                    || args[6].is_empty()
                    || args[6].starts_with("--")))
        {
            return Err(USAGE.into());
        }
        let text = &args[2];
        if text.starts_with('0') || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(USAGE.into());
        }
        let round = text.parse::<u64>().map_err(|_| USAGE.to_owned())?;
        Ok(Self {
            config: Path::new(&args[1]),
            round,
            anchor: Path::new(&args[3]),
            destination: Path::new(&args[4]),
            recipe: args.get(6).map(|value| Path::new(value.as_str())),
        })
    }
}

pub(crate) fn command(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let started = Instant::now();
    command_with_elapsed(args, out, &mut || started.elapsed())
}

fn command_with_elapsed(
    args: &[String],
    out: &mut impl Write,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<(), String> {
    let selected = Arguments::parse(args)?;
    let config = read_config(selected.config, selected.recipe)?;
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || {
        if elapsed() >= wall {
            Err("review export elapsed allowance reached".into())
        } else {
            Ok(())
        }
    };
    checkpoint()?;
    let (store, anchor) = read_anchor(&config, selected.anchor)?;
    let destination = destination(selected.destination, &store)?;
    checkpoint()?;
    let review = replay(
        &config,
        selected.recipe,
        selected.round,
        &anchor,
        &mut checkpoint,
    )?
    .finish_completion()
    .map_err(debug)?;
    let bundle = Bundle::encode(&review, anchor.revision())?;
    checkpoint()?;
    // Every original event and every output byte is checked before filesystem
    // mutation. A partial directory after an I/O failure is never called complete.
    bundle.write_new(&destination, &mut checkpoint)?;
    checkpoint().map_err(|error| {
        format!("{error}; the completed archive remains at {destination:?}; no report was emitted")
    })?;
    out.write_all(bundle.manifest.as_bytes()).and_then(|()| out.flush())
        .map_err(|error| format!("review export report failed: {error}; the completed archive remains at {destination:?}"))?;
    checkpoint().map_err(|error| {
        format!("{error}; the completed archive remains at {destination:?}; the report was already emitted")
    })
}

fn read_config(path: &Path, recipe: Option<&Path>) -> Result<Config, String> {
    if recipe.is_none() {
        return Config::read_rewinding(path);
    }
    #[cfg(target_os = "linux")]
    {
        Config::read_learned_recovery(path)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("the export of a learned history requires the Linux operator profile".into())
    }
}

/// The resolved store, and the anchor that was kept outside it.
fn read_anchor(config: &Config, path: &Path) -> Result<(PathBuf, FileHistoryAnchor), String> {
    let store = fs::canonicalize(&config.store).map_err(debug)?;
    if fs::canonicalize(path).map_err(debug)?.starts_with(&store) {
        return Err(
            "an export needs an independently retained anchor outside the authority store".into(),
        );
    }
    let bytes = read_regular(path, MAX_HISTORY_ANCHOR_BYTES)?;
    let anchor = FileHistoryAnchor::read_trusted(&mut bytes.as_slice(), MAX_HISTORY_ANCHOR_BYTES)
        .map_err(debug)?;
    Ok((store, anchor))
}

fn destination(path: &Path, store: &Path) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .ok_or("an export must have a new final name")?;
    if !matches!(path.components().next_back(), Some(Component::Normal(_))) {
        return Err("an export must have a new final name".into());
    }
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent).map_err(debug)?;
    let path = parent.join(name);
    if path.starts_with(store) {
        return Err("an export must be outside the authority store".into());
    }
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path),
        Ok(_) => Err("the export already exists; it will not be overwritten".into()),
        Err(error) => Err(debug(error)),
    }
}

/// The whole history, replayed for one round. Whoever finishes it checks that it is all
/// there.
fn replay(
    config: &Config,
    recipe: Option<&Path>,
    round: u64,
    anchor: &FileHistoryAnchor,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
) -> Result<FileReviewReplayCursor, String> {
    let cursor = match recipe {
        None => FileOversight::begin_read_review_replay_anchored(
            &config.store,
            &config.profile,
            round,
            anchor,
        )
        .map_err(debug)?,
        #[cfg(target_os = "linux")]
        Some(recipe) => config.begin_learned_review_export(recipe, round, anchor, checkpoint)?,
        #[cfg(not(target_os = "linux"))]
        Some(_) => return Err("a learned history requires the Linux operator profile".into()),
    };
    let mut cursor = cursor.include_refinements().map_err(debug)?;
    while cursor.progress().status == FileReviewReplayStatus::Replaying {
        checkpoint()?;
        cursor
            .advance(cursor.progress().replayed_events, 1)
            .map_err(debug)?;
    }
    checkpoint()?;
    Ok(cursor)
}

struct Bundle {
    anchor: Vec<u8>,
    decision: Vec<u8>,
    observed_anchor: Vec<u8>,
    observed_decision: Vec<u8>,
    manifest: String,
}

impl Bundle {
    fn encode(review: &FileReviewCompletion, anchored_through: u64) -> Result<Self, String> {
        let archive = review.archive();
        let replayed = archive.verify(review.anchor()).map_err(debug)?;
        let (completion, application, inputs, refinement) = match review {
            FileReviewCompletion::Applied(applied) => {
                let application = match applied.application() {
                    Ok(receipt) => {
                        archive
                            .verify_receipt(review.anchor(), receipt)
                            .map_err(debug)?;
                        "{\"status\":\"applied\",\"error\":null}".to_owned()
                    }
                    Err(error) => format!("{{\"status\":\"refused\",\"error\":\"{error:?}\"}}"),
                };
                let inputs = match applied.application_inputs() {
                    None => "missing",
                    Some(value) if value == archive.inputs.as_ref() => "equal_to_reviewed",
                    Some(_) => "changed",
                };
                ("application", application, inputs, "null".to_owned())
            }
            FileReviewCompletion::Refined(refined) => (
                "refinement",
                "{\"status\":\"not_attempted\",\"error\":null}".to_owned(),
                "not_applicable",
                refined.input_revision().to_string(),
            ),
        };
        let anchor = review.anchor().policy.to_bytes().map_err(debug)?;
        let decision = archive.policy.to_bytes().map_err(debug)?;
        let observed_anchor = portable::encode_anchor(review.anchor()).map_err(debug)?;
        let observed_decision = portable::encode_archive(archive).map_err(debug)?;
        let original = &review.anchor().policy;
        let manifest = format!(
            concat!(
                "{{\"schema_version\":\"fa.review-export/2\",\"status\":\"complete\",",
                "\"basis\":\"reconstructed_from_independently_retained_history\",",
                "\"authority\":\"not_issued\",\"source_truth\":\"not_established\",",
                "\"full_input_verified_at_export\":true,\"full_input_archive_exported\":true,",
                "\"portable_evidence\":\"original_full_helper_views_and_accepted_phase_times\",",
                "\"round\":{},\"attempt\":{},\"begin_revision\":{},\"completed_revision\":{},",
                "\"anchored_through\":{},\"verified_journal_revision\":{},",
                "\"consequence\":\"{:?}\",\"completion\":\"{}\",\"application\":{},",
                "\"application_inputs\":\"{}\",\"reviewed_input_revision\":{},",
                "\"refined_input_revision\":{},\"reviewed_input_bytes\":{},",
                "\"started_at\":{},\"completed_at\":{},\"commit_by\":{},\"reveal_by\":{},",
                "\"accepted_commit_count\":{},\"accepted_reveal_count\":{},",
                "\"files\":{{\"anchor.bin\":{},\"decision.bin\":{},",
                "\"observed-anchor.bin\":{},\"observed-decision.bin\":{}}}}}\n"
            ),
            original.round,
            original.attempt,
            review.begin_revision(),
            review.completed_snapshot().revision,
            anchored_through,
            review.journal_snapshot().revision,
            replayed.decision().consequence,
            completion,
            application,
            inputs,
            archive.input_revision,
            refinement,
            archive.inputs.logical_bytes(),
            archive.started_at.0,
            archive.completed_at.0,
            archive.window.commit_by.0,
            archive.window.reveal_by.0,
            archive.commit_times.len(),
            archive.reveal_times.len(),
            anchor.len(),
            decision.len(),
            observed_anchor.len(),
            observed_decision.len()
        );
        Ok(Self {
            anchor,
            decision,
            observed_anchor,
            observed_decision,
            manifest,
        })
    }

    fn write_new(
        &self,
        directory: &Path,
        checkpoint: &mut impl FnMut() -> Result<(), String>,
    ) -> Result<(), String> {
        checkpoint()?;
        DirBuilder::new()
            .mode(0o700)
            .create(directory)
            .map_err(debug)?;
        let write = || -> Result<(), String> {
            write_new(&directory.join("anchor.bin"), &self.anchor)?;
            checkpoint()?;
            write_new(&directory.join("decision.bin"), &self.decision)?;
            checkpoint()?;
            write_new(
                &directory.join("observed-anchor.bin"),
                &self.observed_anchor,
            )?;
            checkpoint()?;
            write_new(
                &directory.join("observed-decision.bin"),
                &self.observed_decision,
            )?;
            checkpoint()?;
            // The complete marker follows every fully synced original capsule.
            write_new(&directory.join("manifest.json"), self.manifest.as_bytes())?;
            File::open(directory)
                .and_then(|file| file.sync_all())
                .map_err(debug)?;
            let parent = directory.parent().ok_or("export parent missing")?;
            File::open(parent)
                .and_then(|file| file.sync_all())
                .map_err(debug)
        };
        let mut write = write;
        write().map_err(|error| format!("review export incomplete at {directory:?}: {error}; no existing archive was overwritten"))
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(debug)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(debug)
}

#[cfg(test)]
#[path = "review_export/tests.rs"]
mod tests;
