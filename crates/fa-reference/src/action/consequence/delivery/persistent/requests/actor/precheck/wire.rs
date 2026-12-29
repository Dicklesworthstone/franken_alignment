//! Bounded exact-precheck bytes, separately provisioned from submit/poll/cancel.
//! Complete-document codecs are separate from bounded framing and Unix I/O;
//! Linux peer admission checks kernel credentials, never effect authority.
mod channel;
#[cfg(target_os = "linux")]
pub mod client;
mod codec;
pub mod discovery;
#[cfg(target_os = "linux")]
mod peer;
pub mod policy;
mod response;
#[cfg(unix)]
mod transport;

pub use super::cache;
use super::{FileActorPrecheckPort, MAX_PRECHECK_QUERIES};
use crate::action::MAX_PAYLOAD_BYTES;
use crate::action::consequence::oversight::actor::ActorError;
use crate::audience::ForActor;
pub use channel::FilePrecheckChannel;
pub use codec::{PrecheckRequest, decode_precheck_request, encode_precheck_request};
#[cfg(target_os = "linux")]
pub use peer::FilePrecheckPeerSession;
pub use response::{PrecheckResponseError, PrecheckWireResponse, decode_precheck_response};
use std::fmt;
#[cfg(unix)]
pub use transport::UnixPrecheckConnection;

/// One JSON document, excluding any transport framing.
pub const MAX_PRECHECK_FRAME_BYTES: usize = MAX_PAYLOAD_BYTES * 2 + 1_024;
pub const MAX_PRECHECK_RESPONSE_BYTES: usize = 1_024;
pub const MAX_PRECHECK_EXCHANGES: usize = MAX_PRECHECK_QUERIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrecheckWireError {
    MalformedRequest,
    UnsupportedVersion,
    Capacity,
    Unavailable,
    Withheld,
}

impl From<ActorError> for PrecheckWireError {
    fn from(error: ActorError) -> Self {
        match error {
            ActorError::MalformedProposal => Self::MalformedRequest,
            ActorError::Capacity => Self::Capacity,
            ActorError::Withheld => Self::Withheld,
            ActorError::Unavailable | ActorError::IdempotencyConflict => Self::Unavailable,
        }
    }
}
impl PrecheckWireError {
    fn name(self) -> &'static str {
        match self {
            Self::MalformedRequest => "malformed_request",
            Self::UnsupportedVersion => "unsupported_version",
            Self::Capacity => "capacity",
            Self::Unavailable => "unavailable",
            Self::Withheld => "withheld",
        }
    }
}

/// The host must explicitly provide a disclosed port. The ordinary actor port
/// cannot create this adapter. It holds no custodian, owner, ticket or permit.
///
/// The frame allowance belongs to this adapter; the evaluation allowance belongs
/// to the original disclosure and is shared with all port clones. Recreating an
/// adapter never renews that evaluation allowance. Neither is a global limiter.
///
/// Exchange consumes one frame slot BEFORE parsing, including malformed bytes.
/// The native port separately charges entered evaluations. There is no framing,
/// socket, I/O, clock read, source refresh or journal write here.
///
/// Precheck is an existing registered rehearsal verb, not submit admission.
pub struct FilePrecheckWire {
    port: FileActorPrecheckPort,
    policy: Option<policy::FileActorPolicyPort>,
    remaining: usize,
}
impl fmt::Debug for FilePrecheckWire {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilePrecheckWire")
            .field("remaining_exchanges", &self.remaining)
            .finish_non_exhaustive()
    }
}
impl FilePrecheckWire {
    pub fn new(port: FileActorPrecheckPort, exchanges: usize) -> Result<Self, PrecheckWireError> {
        if exchanges == 0 || exchanges > MAX_PRECHECK_EXCHANGES {
            return Err(PrecheckWireError::Capacity);
        }
        Ok(Self {
            port,
            policy: None,
            remaining: exchanges,
        })
    }
    /// Only the distinct supervisor-issued full port enables definition reads.
    /// Cloning/narrowing this port never replenishes its original native budget.
    pub fn with_policy(
        port: policy::FileActorPolicyPort,
        exchanges: usize,
    ) -> Result<Self, PrecheckWireError> {
        let mut wire = Self::new(port.prechecks(), exchanges)?;
        wire.policy = Some(port);
        Ok(wire)
    }

    pub(super) fn response_limit(&self) -> usize {
        if self.policy.is_some() {
            policy::MAX_POLICY_RESPONSE_BYTES
        } else {
            MAX_PRECHECK_RESPONSE_BYTES
        }
    }

    pub fn remaining_exchanges(&self) -> usize {
        self.remaining
    }

    /// Original precheck-only typed entry. Discovery does not become a pass.
    pub fn exchange(&mut self, document: &[u8]) -> PrecheckWireResponse {
        if let Err(error) = self.enter() {
            return Self::refusal(error);
        }
        match decode_precheck_request(document) {
            Ok(request) => self.evaluate(request),
            Err(error) => Self::refusal(error),
        }
    }

    /// Complete-document transport entry, without newline framing. All read verbs
    /// spend the SAME exchange allowance before parsing and the SAME native
    /// query allowance after valid decoding. No reconnect can renew either.
    /// Unclassifiable parser/version/capacity refusals retain the original
    /// precheck error envelope; discovery clients must fail closed on it.
    pub fn exchange_frame(&mut self, document: &[u8]) -> Result<Vec<u8>, PrecheckResponseError> {
        if let Err(error) = self.enter() {
            return ForActor::new(Self::refusal(error)).into_inner().encode();
        }
        match codec::decode_wire_request(document) {
            Ok(codec::WireRequest::Precheck(request)) => {
                ForActor::new(self.evaluate(request)).into_inner().encode()
            }
            Ok(codec::WireRequest::Capabilities(request)) => {
                ForActor::new(discovery::PrecheckCapabilitiesResponse {
                    query: Some(request.query),
                    result: match &self.policy {
                        Some(port) => {
                            port.capabilities(request.query, request.expected_policy_epoch)
                        }
                        None => self
                            .port
                            .capabilities(request.query, request.expected_policy_epoch),
                    }
                    .map_err(PrecheckWireError::from),
                })
                .into_inner()
                .encode()
            }
            Ok(codec::WireRequest::Policy(request)) => ForActor::new(policy::PolicyResponse {
                query: Some(request.query),
                result: match &self.policy {
                    Some(port) => port.policy(request.query, request.expected_policy_epoch),
                    // A valid request cannot upgrade an exact-only endpoint.
                    // Retain the same eligibility and entered-query accounting.
                    None => self.port.with_disclosure(|_| {
                        Ok(super::Knowledge::Withheld {
                            authority_required: "exact_policy_disclosure",
                        })
                    }),
                }
                .map_err(PrecheckWireError::from),
            })
            .into_inner()
            .encode(),
            Err(error) => ForActor::new(Self::refusal(error)).into_inner().encode(),
        }
    }

    fn enter(&mut self) -> Result<(), PrecheckWireError> {
        if self.remaining == 0 {
            return Err(PrecheckWireError::Capacity);
        }
        self.remaining -= 1;
        Ok(())
    }

    fn refusal(error: PrecheckWireError) -> PrecheckWireResponse {
        PrecheckWireResponse {
            query: None,
            result: Err(error),
        }
    }

    fn evaluate(&self, request: PrecheckRequest) -> PrecheckWireResponse {
        PrecheckWireResponse {
            query: Some(request.query),
            result: self
                .port
                .check(request.query, &request.proposal)
                .map_err(PrecheckWireError::from),
        }
    }
}

#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod tests;
