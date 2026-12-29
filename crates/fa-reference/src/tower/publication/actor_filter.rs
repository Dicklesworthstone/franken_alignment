//! The one way from the Tower to a caller without operator rights (plan §9.3,
//! FA-INV-031). Every handler already refuses what the caller may not have. This
//! filter does not rely on that: whatever a handler answers, only the actor's own
//! answers and the listed envelope fields leave (`registry/actor_surfaces.json`).
use super::{PublicationResponse, PublicationResult, PublicationTower};
use crate::address_resolver::Address;
use crate::audience::{ForActor, NotActorVisible};
use crate::observation_algebra::{AuthorityKind, Knowledge, UnknownReason};
use crate::tower::{ReasonCode, TowerRequest, Verb};

/// What the filter took out. Anything but zero means that a handler answered
/// something it should have refused. The numbers say how much, never what.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Withdrawn {
    pub results: u64,
    pub fields: u64,
}

/// To be taken out as a whole. Only a type that is declared for operators can
/// be named here, and only one for the actor can be let through.
fn hidden<T: NotActorVisible>(_: T) -> Option<PublicationResult> {
    None
}

/// No wildcard: a new result has to be declared for one audience first.
fn result(result: PublicationResult) -> Option<PublicationResult> {
    use PublicationResult as R;
    match result {
        R::Request(answer) => Some(R::Request(ForActor::new(answer).into_inner())),
        R::Precheck(answer) => Some(R::Precheck(ForActor::new(answer).into_inner())),
        R::Capabilities(answer) => Some(R::Capabilities(ForActor::new(answer).into_inner())),
        R::Refused(state) => Some(R::Refused(state)),
        R::OperatorCapabilities(value) => hidden(value),
        R::Situation(value) => hidden(value),
        R::SituationLinks(value) => hidden(value),
        R::JournalTail(value) => hidden(value),
        R::RequestHistory(value) => hidden(value),
        R::GovernanceLedger(value) => hidden(value),
        R::GovernanceFindings(value) => hidden(value),
        R::Cost(value) => hidden(value),
        R::MediationVerification(value) => hidden(value),
        R::Explanation(value) => hidden(value),
        R::HoldDiagnosis(value) => hidden(value),
        R::ResolutionNext(value) => hidden(value),
        R::Resolution(value) => hidden(value),
        R::CancellationNext(value) => hidden(value),
        R::Cancellation(value) => hidden(value),
        R::ConveneNext(value) => hidden(value),
        R::Convene(value) => hidden(value),
        R::AbandonmentNext(value) => hidden(value),
        R::Abandonment(value) => hidden(value),
        R::NarrowingNext(value) => hidden(value),
        R::Narrowing(value) => hidden(value),
        R::TopologyNext(value) => hidden(value),
        R::TopologyControl(value) => hidden(value),
        R::StreamResetNext(value) => hidden(value),
        R::StreamReset(value) => hidden(value),
        R::Fence(value) => hidden(value),
        R::ReviewExplanation(value) => hidden(value),
        R::RefinementExplanation(value) => hidden(value),
        R::PolicyReplay(value) => hidden(value),
        R::PolicyReplayPage(value) => hidden(value),
        R::PolicyPromotionNext(value) => hidden(value),
        R::PolicyPromotion(value) => hidden(value),
        R::AndonWindowNext(value) => hidden(value),
        R::AndonWindowRegistration(value) => hidden(value),
        R::CredibilityPromotionNext(value) => hidden(value),
        R::CredibilityPromotion(value) => hidden(value),
    }
}

/// The actor learns only that it is not told: the service cannot say, or it has
/// no right to ask. A value, a frontier, a cost or another reason goes.
fn state<T>(value: &mut Knowledge<T>, fields: &mut u64) {
    *value = match value {
        Knowledge::Unknown {
            reason: UnknownReason::Unavailable,
        }
        | Knowledge::Withheld {
            authority_required: AuthorityKind::Verify,
        } => return,
        Knowledge::Unknown { .. } => Knowledge::unknown(UnknownReason::Unavailable),
        _ => Knowledge::withheld(AuthorityKind::Verify),
    };
    *fields += 1;
}

fn reason(code: ReasonCode) -> ReasonCode {
    match code {
        ReasonCode::DeniedByPolicy
        | ReasonCode::MissingRequiredObservation
        | ReasonCode::StaleGeneration
        | ReasonCode::CapabilityUnsupported
        | ReasonCode::BudgetExhausted
        | ReasonCode::OutcomeUnknown
        | ReasonCode::IntegrityFailure
        | ReasonCode::PurposeMismatch
        | ReasonCode::LowerLayerUnverified => code,
        // These are about permits, deadlines and replays, which it never holds.
        ReasonCode::PermitConsumed
        | ReasonCode::DeadlineExpired
        | ReasonCode::ReplayClosureUnavailable => ReasonCode::LowerLayerUnverified,
    }
}

impl PublicationTower {
    /// The part of an answer that a caller without operator rights may have. If
    /// its result is for operators, nothing in it shows that there was one: it is
    /// the same answer as to a caller who has no right to ask at all.
    pub fn for_actor(&self, response: PublicationResponse) -> (PublicationResponse, Withdrawn) {
        let mut envelope = response.envelope;
        let Some(result) = result(response.result) else {
            let mut asked = TowerRequest::new(envelope.operation_id, envelope.address, Verb::Get);
            asked.idempotency_key = envelope.idempotency_key;
            let withdrawn = Withdrawn {
                results: 1,
                fields: 0,
            };
            return (self.withheld(&asked), withdrawn);
        };
        let mut fields = 0;
        let result = match result {
            PublicationResult::Refused(mut value) => {
                state(&mut value, &mut fields);
                PublicationResult::Refused(value)
            }
            answer => answer,
        };
        state(&mut envelope.generation, &mut fields);
        state(&mut envelope.control_seq, &mut fields);
        state(&mut envelope.source_frontiers, &mut fields);
        state(&mut envelope.budgets_remaining, &mut fields);
        state(&mut envelope.realized_cost, &mut fields);
        state(&mut envelope.affordances, &mut fields);
        if let Some(code) = envelope.reason_code {
            envelope.reason_code = Some(reason(code));
            fields += u64::from(envelope.reason_code != Some(code));
        }
        let asked = &envelope.address;
        let own = |address: &Address| address == asked || *address == self.mount;
        for addresses in [&mut envelope.missing, &mut envelope.would_change_this] {
            let before = addresses.len();
            addresses.retain(own);
            fields += u64::from(addresses.len() != before);
        }
        let withdrawn = Withdrawn { results: 0, fields };
        (PublicationResponse { envelope, result }, withdrawn)
    }

    /// What was taken out of the answers of this session so far.
    pub fn withdrawn(&self) -> Withdrawn {
        self.withdrawn
    }

    /// Every answer leaves here.
    pub(super) fn leave(
        &mut self,
        operator: bool,
        response: PublicationResponse,
    ) -> PublicationResponse {
        if operator {
            return response;
        }
        let (response, withdrawn) = self.for_actor(response);
        self.withdrawn.results += withdrawn.results;
        self.withdrawn.fields += withdrawn.fields;
        response
    }
}
