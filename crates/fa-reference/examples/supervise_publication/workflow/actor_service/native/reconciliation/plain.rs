//! Exact anchored receipts without a topology source, live role or new inference.
use super::super::FileOversight;
use super::{
    ActionState, Config, ElapsedTick, Inputs, JournalError, Knowledge, Options, ProtectedInput,
    PublicationProfile, Requirements, USAGE, WireResponse, anchors, andon_settings, bootstrap,
    combine, debug, finish_replay, recipe, requirements,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    guarded::{
        evaluation::andon::generated::FileAndonGeneratedSourceRecovery,
        generated_recovery::FileGuardedGeneratedSourceRecovery,
    },
    stream::generated::checked::source::{
        FileGeneratedSourceRecoveryProgress, FileReconciledGeneratedHistory,
    },
};
use std::{io::Write, path::Path};

enum Cursor {
    Original(FileGuardedGeneratedSourceRecovery),
    Accounted(FileAndonGeneratedSourceRecovery),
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

    fn finish<F>(
        self,
        selected: &Options<'_>,
        inputs: &Inputs,
        clock: F,
    ) -> Result<FileReconciledGeneratedHistory, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        match (self, selected.repair) {
            (Self::Original(run), false) => run.finish_reconciled_receipt_with_anchor(
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
                clock,
            ),
            (Self::Accounted(run), false) => run.finish_reconciled_receipt_with_anchor(
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
                clock,
            ),
            (Self::Original(run), true) => run.finish_reconciled_receipt_checkpoint(
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
                clock,
            ),
            (Self::Accounted(run), true) => run.finish_reconciled_receipt_checkpoint(
                selected.request,
                inputs.generation,
                &inputs.request,
                selected.after,
                clock,
            ),
        }
    }
}

pub(super) fn run<F>(
    args: &[String],
    selected: &Options<'_>,
    config: &Config,
    clock: F,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
    output: &mut impl Write,
) -> Result<(), String>
where
    F: FnOnce() -> ElapsedTick,
{
    let paths = &selected.paths;
    // The plain route has no source checkpoint from which to obtain floors or
    // guard absences. Require the complete independent document before replay.
    let inventory_path = paths.get("--recovery-requirements").ok_or(USAGE)?;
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
    .admit(config, true)?
    .ok_or(USAGE)?;
    let anchor = custody.input().ok_or(USAGE)?;
    let inventory = requirements::read(inventory_path, config)?;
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
    let contract = bootstrap::selection(config, &inputs, publication.as_ref())?;
    let inventory = inventory.requirements(config, &inputs);
    checkpoint()?;
    let run = if let Some((settings, floors)) = &accounting {
        let expected = floors.expected_with_inventory(
            settings,
            config,
            &inputs,
            &contract,
            Some(&inventory),
        )?;
        Cursor::Accounted(
            FileOversight::begin_open_andon_guarded_generated_text_stream_from_source_anchored(
                &config.store,
                config.profile.clone(),
                &expected,
                &inputs.decoder,
                &inputs.tokenizer,
                contract,
                &settings.protocol,
                anchor,
            )
            .map_err(debug)?,
        )
    } else {
        Cursor::Original(
            FileOversight::begin_open_guarded_generated_text_stream_from_source_anchored(
                &config.store,
                config.profile.clone(),
                &inventory,
                &inputs.decoder,
                &inputs.tokenizer,
                contract,
                anchor,
            )
            .map_err(debug)?,
        )
    };
    let receipt = finish_replay(run, checkpoint, Cursor::progress, Cursor::advance,
        |run| run.finish(selected, &inputs, clock)).map_err(|error| format!(
        "native receipt reconciliation unconfirmed: {error}; retain the input history for explicit checkpoint recovery"))?;
    // Retention follows acknowledgment even if a later deadline or response
    // fails. A retry selects the prior anchor explicitly and confirms only the
    // exact triplet; it does not append a new sweep to repair an export.
    let retention = custody.finish_capture(Ok(Some(receipt.history_anchor().clone())), Ok(()));
    let retained = retention.is_ok();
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
    let reported = report(&receipt, selected, retained, output);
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
        "{acknowledged}: {error}; retain the acknowledged history or use explicit checkpoint recovery; no effect retry was sent"))
}

fn report(
    receipt: &FileReconciledGeneratedHistory,
    selected: &Options<'_>,
    history_retained: bool,
    output: &mut impl Write,
) -> Result<(), String> {
    let state = receipt.snapshot();
    let response = WireResponse {
        request: Some(selected.request),
        result: Ok(receipt.outcome().clone()),
    };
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
            "{{\"schema\":\"fa.native-reconciled-history-result/1\",\"knowledge\":{{\"kind\":\"known\",",
            "\"basis\":{{\"class\":\"bounded_model\",\"scope\":\"acknowledged_reference_reconciliation\",",
            "\"authentic_origin\":\"unknown\",\"source_truth\":\"not_established\",\"verified_journal_revision\":\"{}\"}},",
            "\"value\":{{\"request\":\"{}\",\"finish_after_message\":{},\"reconciled_from\":\"{}\",\"revision\":\"{}\",",
            "\"control_sequence\":\"{}\",\"authority_epoch\":\"{}\",\"charged\":\"{}\",\"executions\":\"{}\",",
            "\"history_anchor_retained\":{},\"actor_response\":{},\"unresolved\":[{}]}}}},\"authority\":\"none\"}}\n"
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
        encoded,
        unresolved
    );
    output
        .write_all(text.as_bytes())
        .and_then(|()| output.flush())
        .map_err(debug)
}

#[cfg(test)]
#[path = "plain/tests.rs"]
mod tests;
