//! Project the existing explicit witness profile into the atomic native owner.
//! Parsing and receipt recovery never open a capture, producer or feed file.
use super::{PublicationProfile, FileOversightProfile, JournalError, Error};
use fa_reference::action::consequence::delivery::persistent::RecoveryReserve;
#[cfg(test)]
use fa_reference::action::consequence::delivery::persistent::observed::{FileOversight, FileHumanReviewer};
#[cfg(test)]
use fa_reference::action::consequence::delivery::persistent::observed::decoder::FileDecoderConfig;
use fa_reference::action::consequence::delivery::persistent::observed::credibility::held_out_joint::HeldOutJointPolicy;
use fa_reference::action::consequence::delivery::persistent::observed::stream::generated::checked::{
    GeneratedPublicationProfile, GeneratedPublicationFeed,
    source::{GeneratedSourceProfile, GeneratedSourcePublication},
};
#[cfg(test)]
use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::tokenizer::ByteBpe;
use fa_reference::action::consequence::delivery::stream::StreamProfile;
#[cfg(test)]
use std::path::Path;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourcePolicy;

// The executable cannot accidentally project a joint selection to its weaker
// witness-only fields. Both creation and recovery dispatch the complete choice
// to the existing atomic library constructors; no policy is installed later.
pub(crate) struct NativePublicationSelection {
    publication: GeneratedPublicationProfile,
    joint: Option<HeldOutJointPolicy>,
}
impl NativePublicationSelection {
    pub(crate) fn with_source(self, source: FileSourcePolicy) -> GeneratedSourceProfile {
        let publication = match self.joint {
            Some(policy) => GeneratedSourcePublication::Joint {
                publication: self.publication,
                policy,
            },
            None => GeneratedSourcePublication::Checked(self.publication),
        };
        GeneratedSourceProfile {
            source,
            publication,
        }
    }
}

// Existing tests can still construct legacy images. Live service startup uses
// only the source-backed selection, never the old second-write installation.
#[cfg(test)]
impl NativePublicationSelection {
    pub(crate) fn create(
        self,
        directory: &Path,
        profile: FileOversightProfile,
        decoder: FileDecoderConfig,
        tokenizer: ByteBpe,
    ) -> Result<(FileOversight, FileHumanReviewer), JournalError> {
        match self.joint {
            Some(joint) => FileOversight::create_generated_text_stream_with_joint_publication(
                directory,
                profile,
                decoder,
                tokenizer,
                self.publication,
                joint,
            ),
            None => FileOversight::create_generated_text_stream_checked(
                directory,
                profile,
                decoder,
                tokenizer,
                self.publication,
            ),
        }
    }
    #[allow(dead_code)]
    pub(crate) fn open(
        self,
        directory: &Path,
        profile: FileOversightProfile,
        decoder: &FileDecoderConfig,
        tokenizer: &ByteBpe,
    ) -> Result<(FileOversight, FileHumanReviewer), JournalError> {
        match self.joint {
            Some(joint) => FileOversight::open_generated_text_stream_with_joint_publication(
                directory,
                profile,
                decoder,
                tokenizer,
                self.publication,
                joint,
            ),
            None => {
                let result = FileOversight::open_generated_text_stream_checked(
                    directory,
                    profile,
                    decoder,
                    tokenizer,
                    self.publication,
                )?;
                // The generic opener replays every stored guard and has already
                // fenced. Do not return its stronger owner under an omitted
                // joint selection. No stored guard is disabled by this refusal.
                if result.0.held_out_joint_policy()?.is_some() {
                    return Err(Error::Binding.into());
                }
                Ok(result)
            }
        }
    }
}

impl PublicationProfile {
    /// The generated-source cursor pins the complete selected feed, freshness and
    /// exact-snapshot fallback policy alongside its native accounting contract.
    pub(crate) fn check_native_evaluation(&self) -> Result<(), String> {
        if self.joint.is_some() {
            return Err(
                "native evaluation does not compose held-out publication qualification".into(),
            );
        }
        // Waiting is request-local orchestration over the SAME native feed
        // contract. execute_serviced retains one PreparedPublication, its finite
        // retries and original human approval while servicing Stop and the
        // independent evaluator between deferrals. It installs no new owner,
        // persisted grant or lifetime; all other errors remain terminal.
        Ok(())
    }

    // Retain the original expressly non-joint projection for existing callers.
    // Its refusal cannot be changed into a silent loss of the joint requirement.
    pub(crate) fn generated_profile(
        &self,
        profile: &FileOversightProfile,
        stream: StreamProfile,
        reserve: Option<RecoveryReserve>,
    ) -> Result<GeneratedPublicationProfile, JournalError> {
        self.check_scope(profile)?;
        if self.joint.is_some() {
            return Err(Error::Binding.into());
        }
        self.generated_fields(stream, reserve)
    }

    pub(crate) fn native_selection(
        &self,
        profile: &FileOversightProfile,
        stream: StreamProfile,
        reserve: Option<RecoveryReserve>,
    ) -> Result<NativePublicationSelection, JournalError> {
        let publication = if self.joint.is_some() {
            self.check_scope(profile)?;
            self.generated_fields(stream, reserve)?
        } else {
            self.generated_profile(profile, stream, reserve)?
        };
        Ok(NativePublicationSelection {
            publication,
            joint: self.joint,
        })
    }

    fn generated_fields(
        &self,
        stream: StreamProfile,
        reserve: Option<RecoveryReserve>,
    ) -> Result<GeneratedPublicationProfile, JournalError> {
        if self.snapshot_fallback && self.feed.is_none() {
            return Err(Error::Binding.into());
        }
        Ok(GeneratedPublicationProfile {
            stream,
            reserve,
            limits: self.limits,
            feed: self.feed.as_ref().map(|feed| GeneratedPublicationFeed {
                changes: feed.changes,
                freshness: feed.freshness,
                snapshot_fallback: self.snapshot_fallback,
            }),
        })
    }
}
