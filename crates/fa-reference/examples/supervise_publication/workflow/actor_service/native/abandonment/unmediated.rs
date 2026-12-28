//! Verify the original inventory and accounting before acknowledging an unmediated attempt.
use super::super::super::andon_settings;
use super::super::{
    Config, FileOversight, Inputs, debug, evaluation::recovery::Requirements,
    historical_input::finish_replay, recovery_requirements,
};
use fa_reference::action::consequence::delivery::persistent::{
    abandonment::FileAbandonRequest,
    observed::{
        guarded::{
            FileGuardSet, FileRecoveryFloor, FileRecoveryRequirements, anchored::FileHistoryAnchor,
            evaluation::andon::generated::FileAndonGeneratedSourceRecovery,
            generated_recovery::FileGuardedGeneratedSourceRecovery, recovery::FileAbandonedHistory,
        },
        stream::generated::checked::source::GeneratedSourceProfile,
    },
};

pub(super) fn finish(
    config: &Config,
    inputs: &Inputs,
    selected: GeneratedSourceProfile,
    anchor: &FileHistoryAnchor,
    requirements: Option<&recovery_requirements::Selection>,
    accounting: Option<&(andon_settings::Settings, Requirements)>,
    request: FileAbandonRequest,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
) -> Result<FileAbandonedHistory, String> {
    let requirements = requirements.map(|selection| selection.requirements(config, inputs));
    if let Some((settings, floors)) = accounting {
        let expected = floors.expected_with_inventory(
            settings,
            config,
            inputs,
            &selected,
            requirements.as_ref(),
        )?;
        let run =
            FileOversight::begin_open_andon_guarded_generated_text_stream_from_source_anchored(
                &config.store,
                config.profile.clone(),
                &expected,
                &inputs.decoder,
                &inputs.tokenizer,
                selected,
                &settings.protocol,
                anchor,
            )
            .map_err(debug)?;
        return finish_replay(
            run,
            checkpoint,
            FileAndonGeneratedSourceRecovery::progress,
            FileAndonGeneratedSourceRecovery::advance,
            |run| run.finish_abandoned_with_anchor(request),
        );
    }
    let expected = requirements.unwrap_or_else(|| FileRecoveryRequirements {
        guards: FileGuardSet {
            stream: Some(inputs.stream),
            decoder: Some(inputs.decoder.clone()),
            decoder_stop: None,
            source: Some(config.source_policy),
            identity: None,
            campaigns: None,
            credential: None,
            judges: config.judges(),
        },
        effective_policy: config.profile.delivery.policy.clone(),
        credential_epoch: None,
        minimum: FileRecoveryFloor {
            journal_revision: anchor.revision(),
            control_sequence: 0,
            authority_epoch: 0,
        },
    });
    let run = FileOversight::begin_open_guarded_generated_text_stream_from_source_anchored(
        &config.store,
        config.profile.clone(),
        &expected,
        &inputs.decoder,
        &inputs.tokenizer,
        selected,
        anchor,
    )
    .map_err(debug)?;
    finish_replay(
        run,
        checkpoint,
        FileGuardedGeneratedSourceRecovery::progress,
        FileGuardedGeneratedSourceRecovery::advance,
        |run| run.finish_abandoned_with_anchor(request),
    )
}
