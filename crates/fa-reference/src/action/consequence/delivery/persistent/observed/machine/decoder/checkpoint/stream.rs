//! Pair an ORIGINAL native numerical capture with its confirmed audience cut.
//! Only original TextMessage provenance can supply the generation identity.
use super::{
    CheckpointRequest, FileDecoderCheckpointInfo, HostedCheckpointHandle, Machine, Writer,
};
use crate::Error;
use crate::action::consequence::activation::monitor::decoder::MonitoringStatus;
use crate::action::consequence::activation::monitor::decoder::sampled::generation::GenerationFinish;
use crate::action::consequence::delivery::EndpointOutcome;
use crate::action::consequence::delivery::persistent::observed::stream::generated::{
    FileTextMessageRequest, write_request,
};
use crate::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use crate::action::consequence::delivery::stream::{ReleaseFrame, StreamView};
use crate::action::consequence::gate::containment::MAX_RETAINED_STATE_BYTES;
use crate::action::consequence::oversight::decoder_host::HostedDecoderInspection;
use crate::action::{ActionState, ResolvedTarget};
use std::rc::Rc;

pub(super) struct StreamCapture {
    pub(super) info: FileDecoderCheckpointInfo,
    pub(super) native: HostedCheckpointHandle,
    source: Rc<FileTextMessageRequest>,
    target: ResolvedTarget,
    view: StreamView,
}
impl StreamCapture {
    fn retained_bytes(&self) -> Result<usize, Error> {
        // Conservative fixed identity/profile/counter words plus the complete
        // retained structured audience history. No allocator/RSS claim is made.
        256_usize
            .checked_add(self.view.logical_bytes())
            .ok_or(Error::Limit)
    }
}

impl Machine {
    fn decoder_stream_capture(&self, id: u64) -> Result<&StreamCapture, Error> {
        let history = &self.decoder.as_ref().ok_or(Error::Incomplete)?.checkpoints;
        if history.captures.contains_key(&id) {
            return Err(Error::Binding);
        }
        history.stream_captures.get(&id).ok_or(Error::Missing)
    }

    pub(in crate::action::consequence::delivery::persistent::observed) fn decoder_stream_checkpoint_info(
        &self,
        id: u64,
    ) -> Result<FileDecoderCheckpointInfo, Error> {
        Ok(self.decoder_stream_capture(id)?.info.clone())
    }

    pub(in crate::action::consequence::delivery::persistent::observed) fn decoder_stream_checkpoint_after_request(
        &self,
        id: u64,
    ) -> Result<u64, Error> {
        Ok(self.decoder_stream_capture(id)?.source.request)
    }

    fn decoder_stream_audience(
        &self,
        after_request: u64,
    ) -> Result<(Rc<FileTextMessageRequest>, ResolvedTarget, StreamView), Error> {
        if !self.generated_text_only || self.decoder_contract().is_none() {
            return Err(Error::Binding);
        }
        // Rearming even an optional predictor needs its own original contract.
        if self.broker.action_consistency_required() {
            return Err(Error::Incomplete);
        }
        if self.pending_decoder_generation().is_some() || self.broker.stream_pending().is_some() {
            return Err(Error::Incomplete);
        }
        let control = self.broker.inspect();
        if control.suspended || self.broker.stop_receipt().is_some() {
            return Err(Error::WrongState);
        }
        let (target, view) = self.broker.stream_state().ok_or(Error::Binding)?;
        if view.finished() {
            return Err(Error::WrongState);
        }
        if self.endpoint.stream_view() != Some(view) || self.endpoint.target() != target {
            return Err(Error::Incomplete);
        }
        let source = self
            .native_text_messages
            .get(&after_request)
            .ok_or(Error::Binding)?;
        let FileRequestDisposition::Admitted {
            attempt,
            stage: ActionState::Confirmed,
        } = self.requests.status(after_request)?.disposition
        else {
            return Err(Error::Incomplete);
        };
        let receipt = self.broker.resolution(attempt)?.ok_or(Error::Incomplete)?;
        if receipt.outcome()
            != (EndpointOutcome::Executed {
                resulting_version: target.expected_version,
            })
        {
            return Err(Error::Stale);
        }
        let action = self.actions.get(&attempt).ok_or(Error::Missing)?;
        let frame = ReleaseFrame::decode(&action.spec().payload)?;
        if frame.is_finish()
            || frame.profile() != view.profile()
            || !frame
                .prior_messages()
                .iter()
                .copied()
                .chain(frame.message())
                .eq(view.messages())
            || action.spec().target != Some(source.target)
        {
            return Err(Error::Binding);
        }
        Ok((Rc::clone(source), target, view.clone()))
    }

    pub(super) fn decoder_stream_capture_basis(
        &self,
        after_request: u64,
    ) -> Result<(Rc<FileTextMessageRequest>, ResolvedTarget, StreamView), Error> {
        let basis = self.decoder_stream_audience(after_request)?;
        let source = &basis.0;
        let command = self
            .decoder_text_command(source.generation)
            .ok_or(Error::Missing)?;
        let progress = self.decoder_generation_progress(source.generation)?;
        if progress.generation_revision() != source.generation_revision {
            return Err(Error::Stale);
        }
        let receipt = progress.receipt().ok_or(Error::Incomplete)?;
        let report = receipt.result()?;
        if report.finish() != GenerationFinish::StopToken
            || report.reviewed_prompt_tokens() != report.requested_prompt_tokens()
        {
            return Err(Error::Incomplete);
        }
        let (_, compiled) = command.compile(self.decoder_tokenizer()?)?;
        if receipt.command() != &compiled {
            return Err(Error::Binding);
        }
        let steps = report
            .end_position()
            .checked_sub(command.position())
            .ok_or(Error::Binding)?;
        let revision = command
            .actor_revision()
            .checked_add(steps)
            .ok_or(Error::Overflow)?;
        let actual = self.broker.hosted_decoder()?;
        if actual.status != MonitoringStatus::Ready {
            return Err(Error::WrongState);
        }
        if report.start_position() != command.position()
            || actual.actor_revision != revision
            || actual.position != report.end_position()
        {
            return Err(Error::Stale);
        }
        Ok(basis)
    }

    pub(super) fn execute_decoder_stream_capture(
        &mut self,
        id: u64,
        revision: u64,
        epoch: u64,
        after_request: u64,
    ) -> Result<(), Error> {
        let (source, target, view) = self.decoder_stream_capture_basis(after_request)?;
        let native = self.broker.capture_hosted_checkpoint(id, revision)?;
        let numerical = self.broker.hosted_decoder()?;
        let info = FileDecoderCheckpointInfo {
            checkpoint: id,
            actor_revision: revision,
            authority_epoch: epoch,
            control_sequence: self.broker.inspect().sequence,
            position: numerical.position,
            sampled_draws: numerical.sampled_draws,
        };
        self.decoder
            .as_mut()
            .expect("checked native decoder")
            .checkpoints
            .stream_captures
            .insert(
                id,
                StreamCapture {
                    info,
                    native,
                    source,
                    target,
                    view,
                },
            );
        self.check_decoder_checkpoint_retention()
    }

    fn decoder_stream_metadata_bytes(&self) -> Result<usize, Error> {
        self.decoder
            .as_ref()
            .ok_or(Error::Incomplete)?
            .checkpoints
            .stream_captures
            .values()
            .try_fold(0_usize, |sum, capture| {
                sum.checked_add(capture.retained_bytes()?)
                    .ok_or(Error::Limit)
            })
    }

    pub(super) fn check_decoder_checkpoint_retention(&self) -> Result<(), Error> {
        let total = self
            .broker
            .hosted_recovery_usage()?
            .checkpoint_bytes
            .checked_add(self.decoder_stream_metadata_bytes()?)
            .ok_or(Error::Limit)?;
        if total > MAX_RETAINED_STATE_BYTES {
            return Err(Error::Limit);
        }
        Ok(())
    }

    pub(super) fn check_decoder_stream_reset_boundary(
        &self,
        id: u64,
        first_incident_sequence: u64,
    ) -> Result<(), Error> {
        let saved = self.decoder_stream_capture(id)?;
        if first_incident_sequence == 0 {
            return Err(Error::InvalidInput);
        }
        if saved.info.control_sequence >= first_incident_sequence
            || first_incident_sequence > self.broker.inspect().sequence
        {
            return Err(Error::Stale);
        }
        let (source, target, view) = self.decoder_stream_audience(saved.source.request)?;
        if source.as_ref() != saved.source.as_ref() || target != saved.target || view != saved.view
        {
            return Err(Error::Binding);
        }
        Ok(())
    }

    /// A stored receipt is historical until its ORIGINAL owner, capture, complete
    /// audience and exact restored numerical/control cut are checked together.
    pub(in crate::action::consequence::delivery::persistent::observed) fn decoder_stream_reset_continuation(
        &self,
        id: u64,
        operation: u64,
    ) -> Result<HostedDecoderInspection, Error> {
        let saved = self.decoder_stream_capture(id)?;
        let history = &self.decoder.as_ref().ok_or(Error::Incomplete)?.checkpoints;
        let (request, result) = history.resets.get(&operation).ok_or(Error::Missing)?;
        let CheckpointRequest::StreamReset {
            checkpoint,
            control,
            first_incident_sequence,
            ..
        } = request
        else {
            return Err(Error::Binding);
        };
        if *checkpoint != id {
            return Err(Error::Binding);
        }
        self.check_decoder_stream_reset_boundary(id, *first_incident_sequence)?;
        let receipt = result.as_ref().map_err(|error| *error)?;
        let current = self.broker.inspect();
        if !receipt.control.restored || receipt.resumed_stream.is_none() {
            return Err(Error::WrongState);
        }
        if current.sequence != receipt.control.sequence
            || current.ledger.epoch
                != control
                    .expected_authority_epoch
                    .checked_add(1)
                    .ok_or(Error::Overflow)?
        {
            return Err(Error::Stale);
        }
        let actual = self.broker.hosted_decoder()?;
        if actual.status != MonitoringStatus::Ready {
            return Err(Error::WrongState);
        }
        if actual.actor_revision != receipt.actor_revision
            || actual.position != receipt.position
            || actual.sampled_draws != receipt.sampled_draws
            || actual.position != saved.info.position
            || actual.sampled_draws != saved.info.sampled_draws
        {
            return Err(Error::Stale);
        }
        Ok(actual)
    }

    pub(super) fn write_decoder_stream_basis(&self, w: &mut Writer, id: u64) -> Result<(), Error> {
        let saved = self.decoder_stream_capture(id)?;
        write_request(w, &saved.source)?;
        w.target(saved.target)?;
        let profile = saved.view.profile();
        w.u64(profile.id())?;
        w.u64(profile.generation())?;
        w.count(profile.max_messages())?;
        w.count(profile.max_message_bytes())?;
        w.count(profile.max_stream_bytes())?;
        w.u64(saved.info.control_sequence)?;
        w.u8(u8::from(saved.view.finished()))?;
        w.count(saved.view.message_count())?;
        for message in saved.view.messages() {
            w.blob(message.as_bytes())?;
        }
        w.count(self.decoder_stream_metadata_bytes()?)
    }
}
