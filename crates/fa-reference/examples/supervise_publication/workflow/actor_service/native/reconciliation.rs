//! Settle an original native receipt without reopening a live actor or source.
#[path = "reconciliation/plain.rs"]
mod plain;
#[path = "reconciliation/requirements.rs"]
mod requirements;

use super::super::andon_settings;
use super::{
    Config, ElapsedTick, Inputs, PublicationProfile, anchors, bootstrap, debug,
    evaluation::recovery::Requirements,
    historical_input::{ProtectedInput, finish_replay},
    recipe, topology,
};
use crate::workflow::continuation::{
    checkpoint::{AcknowledgedOutput, combine},
    guarded::mediated::profile::Selection,
};
use fa_reference::action::{
    ActionState,
    consequence::{
        delivery::persistent::{
            JournalError,
            observed::{
                driver::topology::checkpoint::TopologyCheckpoint,
                guarded::{
                    evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery,
                    mediated::generated::{
                        FileGeneratedReceiptTopologyRecovery, FileMediatedGeneratedSourceRecovery,
                    },
                },
                stream::generated::checked::source::{
                    FileGeneratedSourceRecoveryProgress, FileReconciledGeneratedReceipt,
                },
            },
        },
        oversight::{actor::Knowledge, actor_wire::WireResponse},
    },
};
use std::{
    collections::BTreeMap,
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

const USAGE: &str = "usage: supervise_publication reconcile-receipts CONFIG REQUEST_ID --native-text RECIPE --history-anchor INPUT --retain-history-anchor NEW_OUTPUT (--topology-profile V2_PROFILE | --recovery-requirements REQUIREMENTS) [--publication-profile PROFILE] [--andon PROFILE --evaluation-recovery FLOORS] [--recovery-requirements REQUIREMENTS] [--finish-after-message PREVIOUS_REQUEST] [--recover-receipt-checkpoint]";

struct Options<'a> {
    paths: BTreeMap<&'a str, &'a Path>,
    request: u64,
    after: Option<u64>,
    repair: bool,
}

fn request_id(value: &str) -> Result<u64, String> {
    let id = value.parse::<u64>().map_err(|_| USAGE.to_owned())?;
    if id == 0 || id.to_string() != value {
        return Err(USAGE.into());
    }
    Ok(id)
}

fn options(args: &[String]) -> Result<Options<'_>, String> {
    if !(11..=22).contains(&args.len())
        || args[0] != "reconcile-receipts"
        || args[1..3]
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut selected = Options {
        paths: BTreeMap::new(),
        request: request_id(&args[2])?,
        after: None,
        repair: false,
    };
    let mut at = 3;
    while at < args.len() {
        let flag = args[at].as_str();
        if flag == "--recover-receipt-checkpoint" {
            if std::mem::replace(&mut selected.repair, true) {
                return Err(USAGE.into());
            }
            at += 1;
            continue;
        }
        let value = args.get(at + 1).ok_or(USAGE)?;
        if value.is_empty() || value.starts_with("--") {
            return Err(USAGE.into());
        }
        if flag == "--finish-after-message" {
            if selected.after.replace(request_id(value)?).is_some() {
                return Err(USAGE.into());
            }
        } else if !matches!(
            flag,
            "--native-text"
                | "--topology-profile"
                | "--history-anchor"
                | "--retain-history-anchor"
                | "--publication-profile"
                | "--andon"
                | "--evaluation-recovery"
                | "--recovery-requirements"
        ) || selected.paths.insert(flag, Path::new(value)).is_some()
        {
            return Err(USAGE.into());
        }
        at += 2;
    }
    if ![
        "--native-text",
        "--history-anchor",
        "--retain-history-anchor",
    ]
    .iter()
    .all(|key| selected.paths.contains_key(key))
        || (!selected.paths.contains_key("--topology-profile")
            && !selected.paths.contains_key("--recovery-requirements"))
        || selected.paths.contains_key("--andon")
            != selected.paths.contains_key("--evaluation-recovery")
        || selected.after == Some(selected.request)
    {
        return Err(USAGE.into());
    }
    Ok(selected)
}

enum Cursor {
    Original(FileMediatedGeneratedSourceRecovery),
    Accounted(FileMediatedAndonGeneratedSourceRecovery),
}

impl Cursor {
    fn progress(&self) -> FileGeneratedSourceRecoveryProgress {
        match self {
            Self::Original(run) => run.progress(),
            Self::Accounted(run) => run.progress(),
        }
    }

    fn advance(
        &mut self,
        expected: usize,
        maximum: usize,
    ) -> Result<FileGeneratedSourceRecoveryProgress, JournalError> {
        match self {
            Self::Original(run) => run.advance(expected, maximum),
            Self::Accounted(run) => run.advance(expected, maximum),
        }
    }

    fn repair(
        self,
        saved: &TopologyCheckpoint,
        selected: &Options<'_>,
        inputs: &Inputs,
    ) -> Result<FileGeneratedReceiptTopologyRecovery, JournalError> {
        match self {
            Self::Original(run) => run.require_receipt_checkpoint(
                saved,
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
            ),
            Self::Accounted(run) => run.require_receipt_checkpoint(
                saved,
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
            ),
        }
    }

    fn finish<F>(
        self,
        saved: &TopologyCheckpoint,
        selected: &Options<'_>,
        inputs: &Inputs,
        clock: F,
    ) -> Result<FileReconciledGeneratedReceipt, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        match self {
            Self::Original(run) => run.finish_reconciled_receipt_with_checkpoint(
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
                saved,
                clock,
            ),
            Self::Accounted(run) => run.finish_reconciled_receipt_with_checkpoint(
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
                saved,
                clock,
            ),
        }
    }
}

pub(crate) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let started = Instant::now();
    command_with_elapsed(args, output, crate::workflow::clock, &mut || {
        started.elapsed()
    })
}

/// One elapsed deadline covers intake and each original replay event. The
/// trusted effect clock belongs only to the sealed finalizer after Ready.
pub(super) fn command_with_elapsed<F>(
    args: &[String],
    output: &mut impl Write,
    clock: F,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<(), String>
where
    F: FnOnce() -> ElapsedTick,
{
    let selected = options(args)?;
    let paths = &selected.paths;
    let config = Config::read(Path::new(&args[1]))?;
    let deadline = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || {
        if elapsed() < deadline {
            Ok(())
        } else {
            Err("native receipt reconciliation deadline reached".to_owned())
        }
    };
    checkpoint()?;
    if !paths.contains_key("--topology-profile") {
        return plain::run(args, &selected, &config, clock, &mut checkpoint, output);
    }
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
    for (&name, &path) in paths {
        if name != "--native-text" {
            protect(path)?;
        }
    }
    let topology = Selection::read(paths["--topology-profile"])?;
    if !topology.checkpoint_selected() {
        return Err(USAGE.into());
    }
    let destination = topology.acknowledged_output().ok_or(USAGE)?;
    protect(destination)?;
    for input in topology.input_paths() {
        protect(input)?;
    }
    let source_output = AcknowledgedOutput::admit(&config, destination)?;
    let publication = paths
        .get("--publication-profile")
        .copied()
        .map(PublicationProfile::read)
        .transpose()?;
    if let Some(profile) = &publication {
        if paths.contains_key("--andon") {
            profile.check_native_evaluation()?;
        }
        for path in profile.input_paths() {
            protect(path)?;
        }
    }
    let custody = anchors::Options::from_paths(
        Some(paths["--history-anchor"].display().to_string()),
        Some(paths["--retain-history-anchor"].display().to_string()),
    )?
    .admit(&config, true)?
    .ok_or(USAGE)?;
    let anchor = custody.input().ok_or(USAGE)?;
    // Only the independently retained initial documents and checkpoint are
    // read. The declared next source is protected from aliasing, never opened.
    let history = topology.history(&config, &mut checkpoint)?;
    let saved = history.checkpoint().ok_or(USAGE)?;
    history.minimum(anchor, saved.minimum())?;
    let inventory = paths
        .get("--recovery-requirements")
        .map(|path| requirements::read(path, &config))
        .transpose()?;
    let accounting = match (paths.get("--andon"), paths.get("--evaluation-recovery")) {
        (Some(path), Some(floors)) => Some((
            andon_settings::Settings::read(path)?,
            Requirements::read(floors)?,
        )),
        _ => None,
    };
    checkpoint()?;
    let recipe_path = paths["--native-text"];
    ProtectedInput::check(&protected, recipe_path)?;
    let inputs = recipe::load_with_path_check(
        recipe_path,
        config.profile.delivery.scope.tenant,
        config.profile.delivery.limits.bytes,
        |path| ProtectedInput::check(&protected, path),
    )?;
    let contract = bootstrap::selection(&config, &inputs, publication.as_ref())?;
    let inventory = inventory
        .as_ref()
        .map(|selected| selected.requirements(&config, &inputs));
    checkpoint()?;
    let run = if let Some((settings, floors)) = &accounting {
        Cursor::Accounted(floors.begin_mediated_with_inventory(
            settings,
            &config,
            &inputs,
            contract,
            &history,
            anchor,
            inventory.as_ref(),
        )?)
    } else {
        Cursor::Original(topology::begin_original_with_inventory(
            &config, &inputs, contract, &history, anchor, inventory,
        )?)
    };
    // Repair is explicit. It can confirm the one exact visible successor after
    // an interrupted export, never reinterpret arbitrary later work as a retry.
    let receipt = if selected.repair {
        let run = run.repair(saved, &selected, &inputs).map_err(debug)?;
        finish_replay(run, &mut checkpoint, FileGeneratedReceiptTopologyRecovery::progress,
            FileGeneratedReceiptTopologyRecovery::advance,
            |run| run.finish_reconciled_receipt_with_history(clock))
    } else {
        finish_replay(run, &mut checkpoint, Cursor::progress, Cursor::advance,
            |run| run.finish(saved, &selected, &inputs, clock))
    }.map_err(|error| format!(
        "native receipt reconciliation unconfirmed: {error}; retain the input pair for explicit checkpoint recovery"))?;
    // A successful replacement is never repeated because either independent
    // export, a later deadline or the response writer fails. Attempt both files.
    let retained_history =
        custody.finish_capture(Ok(Some(receipt.history_anchor().clone())), Ok(()));
    let retained_source = source_output.retain(receipt.topology_checkpoint());
    let history_retained = retained_history.is_ok();
    let source_retained = retained_source.is_ok();
    let retention = combine(retained_history, retained_source);
    let acknowledged = format!(
        "native receipt reconciliation acknowledged at revision {}",
        receipt.history_anchor().revision()
    );
    if let Err(error) = checkpoint() {
        return combine(
            retention,
            Err(format!("{acknowledged}: {error}; no effect retry was sent")),
        );
    }
    let reported = report(
        &receipt,
        &selected,
        history_retained,
        source_retained,
        output,
    );
    let result = combine(retention, reported);
    let result = if matches!(receipt.outcome(), Knowledge::Known { .. }) {
        result
    } else {
        combine(
            result,
            Err(
                "selected native receipt remains unresolved; inspect its original observation"
                    .into(),
            ),
        )
    };
    combine(result, checkpoint()).map_err(|error| format!(
        "{acknowledged}: {error}; retain the acknowledged pair or use explicit checkpoint recovery; no effect retry was sent"))
}

fn report(
    receipt: &FileReconciledGeneratedReceipt,
    selected: &Options<'_>,
    history_retained: bool,
    source_retained: bool,
    output: &mut impl Write,
) -> Result<(), String> {
    let state = receipt.snapshot();
    let response = WireResponse {
        request: Some(selected.request),
        result: Ok(receipt.outcome().clone()),
    };
    // The original fixed actor encoder supplies all outcome/basis semantics.
    // No generated text, source bytes, model tensors or credentials are emitted.
    let encoded = String::from_utf8(response.encode()).map_err(debug)?;
    let unresolved = state
        .control
        .ledger
        .stages
        .iter()
        .filter_map(|(id, stage)| {
            matches!(
                stage,
                ActionState::Dispatching | ActionState::Unknown | ActionState::IrrecoverablyUnknown
            )
            .then(|| format!("\"{id}\""))
        })
        .collect::<Vec<_>>()
        .join(",");
    let after = selected
        .after
        .map_or_else(|| "null".to_owned(), |id| format!("\"{id}\""));
    let text = format!(
        concat!(
            "{{\"schema\":\"fa.native-reconciled-receipt-result/1\",\"knowledge\":{{\"kind\":\"known\",",
            "\"basis\":{{\"class\":\"bounded_model\",\"scope\":\"acknowledged_reference_reconciliation\",",
            "\"authentic_origin\":\"unknown\",\"source_truth\":\"not_established\",\"verified_journal_revision\":\"{}\"}},",
            "\"value\":{{\"request\":\"{}\",\"finish_after_message\":{},\"reconciled_from\":\"{}\",\"revision\":\"{}\",",
            "\"control_sequence\":\"{}\",\"authority_epoch\":\"{}\",\"charged\":\"{}\",\"executions\":\"{}\",",
            "\"history_anchor_retained\":{},\"topology_checkpoint_retained\":{},\"source_available\":{},",
            "\"actor_response\":{},\"unresolved\":[{}]}}}},\"authority\":\"none\"}}\n"
        ),
        state.revision,
        selected.request,
        after,
        receipt.reconciled_from(),
        state.revision,
        state.control.sequence,
        state.control.ledger.epoch,
        state.control.ledger.charged,
        state.executions,
        history_retained,
        source_retained,
        receipt.topology_checkpoint().available(),
        encoded,
        unresolved
    );
    output
        .write_all(text.as_bytes())
        .and_then(|()| output.flush())
        .map_err(debug)
}
