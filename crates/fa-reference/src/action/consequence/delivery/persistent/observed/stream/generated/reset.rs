//! Explicit new native text intent after a paired stream reset. Ordinary
//! receipt-confirmed continuation keeps its strict unchanged-predecessor law.
use super::continuation::prepare_at_cut;
use super::{Error, FileOversight, JournalError};
use crate::action::consequence::activation::monitor::decoder::sampled::generation::text::TextGenerationRequest;
use crate::action::consequence::delivery::persistent::observed::decoder::{
    checkpoint::stream::FileDecoderStreamCheckpoint, text::FileTextGenerationCommand,
};

impl FileOversight {
    /// Prepare a fresh generation from the ORIGINAL stored successful typed reset
    /// and branded checkpoint, at its unchanged restored numerical/control and
    /// complete audience cut. No caller-supplied receipt or equal-output result
    /// can supply this authority-free predecessor. Existing generation IDs remain
    /// consumed; original lifetime budgets and full-frame publication remain.
    ///
    /// This read may run while recovered inference is paused. Beginning still
    /// requires explicit original resume, current time/source and all selected
    /// qualification gates. A new Message still needs ordinary helper and human
    /// approval; after its receipt is confirmed ordinary Finish applies.
    pub fn prepare_decoder_text_after_stream_reset(
        &self,
        checkpoint: &FileDecoderStreamCheckpoint,
        operation: u64,
        generation: u64,
        request: TextGenerationRequest,
    ) -> Result<FileTextGenerationCommand, JournalError> {
        self.check_decoder_stream_checkpoint(checkpoint)?;
        if operation == 0 || generation == 0 {
            return Err(Error::InvalidInput.into());
        }
        match self.decoder_generation_progress(generation) {
            Ok(_) => return Err(Error::Duplicate.into()),
            Err(JournalError::Contract(Error::Missing)) => {}
            Err(error) => return Err(error),
        }
        let numerical = self
            .machine
            .decoder_stream_reset_continuation(checkpoint.id(), operation)?;
        let state = self.stream_snapshot()?;
        prepare_at_cut(self, state, numerical, generation, request)
    }

    /// Recheck that exact original reset cut and delegate the existing durable
    /// text-intent transaction. No computation or publication occurs here. Once
    /// an intent exists, use its original begin/recovery API, not a new generation
    /// ID or this fresh-initiation check. Extra publication or numerical progress
    /// cannot be rebased away by a historical successful reset acknowledgment.
    pub fn begin_decoder_text_after_stream_reset(
        &mut self,
        revision: u64,
        checkpoint: &FileDecoderStreamCheckpoint,
        operation: u64,
        command: FileTextGenerationCommand,
    ) -> Result<(), JournalError> {
        self.check_decoder_stream_checkpoint(checkpoint)?;
        if revision != self.revision() {
            return Err(Error::Stale.into());
        }
        let expected = self.prepare_decoder_text_after_stream_reset(
            checkpoint,
            operation,
            command.id(),
            command.request().clone(),
        )?;
        if expected != command {
            return Err(Error::Binding.into());
        }
        self.begin_decoder_text(revision, command)
    }
}
