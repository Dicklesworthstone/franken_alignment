//! Prepare another message on the ORIGINAL native stream and numerical owner.
//! This is a new-intent precondition, not a new journal format or grant.
use super::{Error, FileOversight, GenerationFinish, JournalError, MonitoringStatus};
mod finish;

use crate::action::ActionState;
use crate::action::consequence::activation::monitor::decoder::sampled::generation::text::TextGenerationRequest;
use crate::action::consequence::delivery::EndpointOutcome;
use crate::action::consequence::delivery::persistent::observed::decoder::text::FileTextGenerationCommand;
use crate::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use crate::action::consequence::delivery::stream::ReleaseFrame;

impl FileOversight {
    /// A successor review can reconsider only the exact completed native effect
    /// still waiting at its original numerical and receipt-confirmed audience
    /// cut. It never rebuilds a proposal from caller text or reruns generation.
    pub(in super::super::super) fn check_convened_native_text(
        &self,
        request: u64,
    ) -> Result<(), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if !self.generated_text_stream_required()?
            || self.machine.decoder_contract().is_none()
            || self.machine.decoder_paused()
            || self.pending_decoder_generation()?.is_some()
        {
            return Err(Error::Incomplete.into());
        }
        let state = self.stream_snapshot()?;
        if state.pending.is_some() || state.confirmed != state.published {
            return Err(Error::Incomplete.into());
        }
        if state.confirmed.finished() {
            return Err(Error::WrongState.into());
        }
        let action = self.request_action(request)?;
        let frame = ReleaseFrame::decode(&action.spec().payload)?;
        if frame.profile() != state.confirmed.profile()
            || !frame
                .prior_messages()
                .iter()
                .copied()
                .eq(state.confirmed.messages())
            || action.spec().target != Some(state.confirmed_target)
            || state.confirmed_target != state.publication.target
        {
            return Err(Error::Stale.into());
        }
        let mut current = if frame.message().is_some() {
            let source = self.decoder_text_message_request(request)?;
            self.machine.current_decoder_text_message_spec(source)?
        } else {
            // Finish discloses no new text, but still belongs to the latest
            // confirmed native Message and its unchanged numerical predecessor.
            // A generic or empty Finish cannot invent that source linkage.
            let previous = self
                .events
                .iter()
                .rev()
                .find_map(|event| match event {
                    super::Event::TextMessage(source, _)
                        if matches!(
                            self.request_status(source.request),
                            Ok(status)
                                if matches!(
                                    status.disposition,
                                    FileRequestDisposition::Admitted {
                                        stage: ActionState::Confirmed,
                                        ..
                                    }
                                )
                        ) =>
                    {
                        Some(source.request)
                    }
                    _ => None,
                })
                .ok_or(Error::Incomplete)?;
            self.decoder_text_finish_request(previous, request)?;
            confirmed_cut(self, previous)?;
            self.machine
                .broker
                .stream_finish_spec(action.spec().deadline)?
        };
        // The stream builder carries no witnesses; the original proposal froze
        // the policy's complete set into this action. Admission and Begin each
        // evaluate that set again, so only the message and its cut are derived.
        current
            .required_witnesses
            .clone_from(&action.spec().required_witnesses);
        if &current != action.spec() {
            return Err(Error::Binding.into());
        }
        Ok(())
    }

    /// Prepare a NEW native generation after the last receipt-confirmed message.
    /// The raw prompt is additional input to the retained numerical context; no
    /// chat template, reset, model replacement, output replay or seed is inferred.
    ///
    /// Require the exact native source, original Executed receipt, complete latest
    /// message boundaries, no outstanding stream/generation, and the unchanged
    /// numerical predecessor. Admit the entire requested horizon and maximum
    /// output against REMAINING context/disclosure space before new computation.
    /// A published-but-unreconciled message, cancelled request, older prefix,
    /// finished stream or superseding numerical work cannot supply this cut.
    ///
    /// Pure preparation also works while recovery is paused and time/source or
    /// qualification is stale. The command is NOT permission to run: the original
    /// source/clock/qualification checks and explicit resume still apply at begin.
    /// All lifetime numerical/monitoring spend survives; only the new request has
    /// a new explicitly supplied per-request budget. No storage or I/O occurs.
    ///
    /// Generation IDs are never reusable, even for identical input. Once an intent
    /// exists, recover/retry that ORIGINAL command instead of preparing it again.
    pub fn prepare_decoder_text_continuation(
        &self,
        after_request: u64,
        generation: u64,
        request: TextGenerationRequest,
    ) -> Result<FileTextGenerationCommand, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if after_request == 0 || generation == 0 {
            return Err(Error::InvalidInput.into());
        }
        if !self.generated_text_stream_required()? {
            return Err(Error::Binding.into());
        }
        match self.decoder_generation_progress(generation) {
            Ok(_) => return Err(Error::Duplicate.into()),
            Err(JournalError::Contract(Error::Missing)) => {}
            Err(error) => return Err(error),
        }
        let (state, numerical) = confirmed_cut(self, after_request)?;
        prepare_at_cut(self, state, numerical, generation, request)
    }

    /// Recheck the complete continuation cut and freeze the ORIGINAL text intent
    /// in its existing one-image transaction. No token is computed by this call.
    /// A prepared command cannot survive intervening inference or publication.
    /// This is fresh initiation, not a second idempotency book: after commitment,
    /// use begin_decoder_text's exact retry or ordinary text recovery by ID.
    pub fn begin_decoder_text_continuation(
        &mut self,
        revision: u64,
        after_request: u64,
        command: FileTextGenerationCommand,
    ) -> Result<(), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if revision != self.revision() {
            return Err(Error::Stale.into());
        }
        let expected = self.prepare_decoder_text_continuation(
            after_request,
            command.id(),
            command.request().clone(),
        )?;
        if expected != command {
            return Err(Error::Binding.into());
        }
        self.begin_decoder_text(revision, command)
    }
}

// The original continuation horizon/tokenizer/disclosure admission, shared by
// explicit stream-reset continuation only AFTER its distinct original cut check.
pub(super) fn prepare_at_cut(
    host: &FileOversight,
    state: crate::action::consequence::delivery::persistent::observed::stream::FileStreamSnapshot,
    numerical: crate::action::consequence::oversight::decoder_host::HostedDecoderInspection,
    generation: u64,
    request: TextGenerationRequest,
) -> Result<FileTextGenerationCommand, JournalError> {
    let revision = numerical.actor_revision;
    let profile = state.confirmed.profile();
    if request.max_new_tokens == 0
        || request.max_output_bytes == 0
        || request.stop_tokens.is_empty()
    {
        return Err(Error::InvalidInput.into());
    }
    if state.confirmed.message_count() >= profile.max_messages()
        || request.max_output_bytes > profile.max_message_bytes()
        || request.max_output_bytes
            > profile
                .max_stream_bytes()
                .checked_sub(state.confirmed.visible().len())
                .ok_or(Error::Binding)?
    {
        return Err(Error::Limit.into());
    }
    let command =
        FileTextGenerationCommand::new(generation, revision, numerical.position, request)?;
    let tokenizer = host.machine.decoder_tokenizer()?;
    for id in &command.request().stop_tokens {
        if !tokenizer.is_control(*id)? {
            return Err(Error::Binding.into());
        }
    }
    let (_, compiled) = command.compile(tokenizer)?;
    let horizon = compiled
        .request()
        .prompt
        .len()
        .checked_add(compiled.request().max_new_tokens)
        .ok_or(Error::Overflow)?;
    let horizon = u64::try_from(horizon).map_err(|_| Error::Limit)?;
    let context = host
        .machine
        .decoder_contract()
        .ok_or(Error::Incomplete)?
        .profile()
        .shape()
        .context;
    if numerical
        .position
        .checked_add(horizon)
        .ok_or(Error::Overflow)?
        > context as u64
    {
        return Err(Error::Limit.into());
    }
    revision.checked_add(horizon).ok_or(Error::Overflow)?;
    Ok(command)
}

// Both another message and explicit closure start at the SAME confirmed native
// cut. Closure adds no tokens/bytes, so it does not borrow continuation capacity.
fn confirmed_cut(
    host: &FileOversight,
    after_request: u64,
) -> Result<
    (
        crate::action::consequence::delivery::persistent::observed::stream::FileStreamSnapshot,
        crate::action::consequence::oversight::decoder_host::HostedDecoderInspection,
    ),
    JournalError,
> {
    if host.fault.is_some() {
        return Err(JournalError::Unavailable);
    }
    if after_request == 0 {
        return Err(Error::InvalidInput.into());
    }
    if !host.generated_text_stream_required()? {
        return Err(Error::Binding.into());
    }
    if host.pending_decoder_generation()?.is_some() {
        return Err(Error::Incomplete.into());
    }
    let state = host.stream_snapshot()?;
    if state.pending.is_some() || state.confirmed != state.published {
        return Err(Error::Incomplete.into());
    }
    if state.confirmed.finished()
        || state.publication.stop.is_some()
        || state.publication.control.suspended
    {
        return Err(Error::WrongState.into());
    }
    let source = host.decoder_text_message_request(after_request)?;
    if !matches!(
        host.request_status(after_request)?.disposition,
        FileRequestDisposition::Admitted {
            stage: ActionState::Confirmed,
            ..
        }
    ) {
        return Err(Error::Incomplete.into());
    }
    match host.request_resolution(after_request)? {
        Some(EndpointOutcome::Executed { resulting_version })
            if resulting_version == state.confirmed_target.expected_version => {}
        _ => return Err(Error::Stale.into()),
    }
    let action = host.request_action(after_request)?;
    let frame = ReleaseFrame::decode(&action.spec().payload)?;
    if frame.is_finish()
        || frame.profile() != state.confirmed.profile()
        || !frame
            .prior_messages()
            .iter()
            .copied()
            .chain(frame.message())
            .eq(state.confirmed.messages())
        || state.confirmed_target != state.publication.target
    {
        return Err(Error::Binding.into());
    }
    let previous = host.decoder_text_generation(source.generation)?;
    let report = previous.result()?.generation();
    if report.finish() != GenerationFinish::StopToken
        || host
            .decoder_generation_progress(source.generation)?
            .generation_revision()
            != source.generation_revision
    {
        return Err(Error::Binding.into());
    }
    let steps = report
        .end_position()
        .checked_sub(previous.command().position())
        .ok_or(Error::Binding)?;
    let revision = previous
        .command()
        .actor_revision()
        .checked_add(steps)
        .ok_or(Error::Overflow)?;
    let numerical = host.decoder_inspection()?.numerical;
    if numerical.status != MonitoringStatus::Ready {
        return Err(Error::WrongState.into());
    }
    if numerical.position != report.end_position() || numerical.actor_revision != revision {
        return Err(Error::Stale.into());
    }
    Ok((state, numerical))
}

#[cfg(test)]
mod tests;
