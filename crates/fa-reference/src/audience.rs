//! Who may read a value (plan §9.3, FI-A15, FI-A16, FA-INV-008, FA-INV-031).
//!
//! The votes, the reasons and everything else about the judges stay hidden from
//! the actor. A type is declared for one audience, and Rust allows only one
//! declaration, so no type is for both. Whatever is written to the actor goes
//! through [`ForActor`], which takes only what is declared for it. A type that
//! nobody has declared is not for the actor either.
//!
//! An answer to the actor can hold what it may know:
//!
//! ```
//! use fa_reference::action::consequence::oversight::actor_wire::{WireError, WireResponse};
//! use fa_reference::audience::ForActor;
//! struct Answer {
//!     action: ForActor<WireResponse>,
//! }
//! let result = Err(WireError::Withheld);
//! let answer = Answer {
//!     action: ForActor::new(WireResponse { request: None, result }),
//! };
//! assert!(answer.action.into_inner().result.is_err());
//! ```
//!
//! The same answer with a judge's vote in it does not compile:
//!
//! ```compile_fail,E0271
//! use fa_reference::audience::ForActor;
//! use fa_reference::round::Verdict;
//! struct Answer {
//!     action: ForActor<Verdict>,
//! }
//! ```
//!
//! Nor does one with a text that nobody has declared:
//!
//! ```compile_fail,E0277
//! use fa_reference::audience::ForActor;
//! struct Answer {
//!     action: ForActor<String>,
//! }
//! ```
use crate::action::consequence::congress::{CongressPolicy, MemberPolicy, RoundEvaluation};
use crate::action::consequence::delivery::persistent::requests::actor::precheck_wire::{
    PrecheckWireResponse, discovery::PrecheckCapabilitiesResponse, policy::PolicyResponse,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileExplanationResult, FileInspectionResult, FileReviewExplanation,
};
use crate::action::consequence::oversight::actor_wire::WireResponse;
use crate::action::consequence::oversight::credibility::{
    Assessment, CredibilityReport, MemberMetrics, PairOfJudges, SharedMisses,
};
use crate::action::consequence::oversight::escalation::{EscalationReport, Objection, Quotation};
use crate::action::consequence::oversight::human::{EarlierStops, HumanRequest, StoppedReview};
use crate::action::consequence::oversight::learning::export::LearningExport;
use crate::action::consequence::oversight::learning::{LearningSet, LearningVote};
use crate::action::consequence::oversight::{CommitteeContract, CommitteeInput, HelperContract};
use crate::action::consequence::{Consequence, Decision, DecisionInputs, Rule};
use crate::reducer::{Reduction, Vote};
use crate::round::{MemberOutcome, Round, Verdict};
use crate::tower::publication::{
    LinkedAbandonment, LinkedAbandonmentNext, LinkedAndonWindowNext, LinkedAndonWindowRegistration,
    LinkedCancellation, LinkedCancellationNext, LinkedConvene, LinkedConveneNext, LinkedCost,
    LinkedCredibilityPromotion, LinkedCredibilityPromotionNext, LinkedFence,
    LinkedGovernanceFindings, LinkedGovernanceLedger, LinkedHoldDiagnosis, LinkedJournalTail,
    LinkedMediationVerification, LinkedNarrowing, LinkedNarrowingNext, LinkedOperatorCapabilities,
    LinkedPolicyPromotion, LinkedPolicyPromotionNext, LinkedPolicyReplay, LinkedPolicyReplayPage,
    LinkedRefinementExplanation, LinkedRequestHistory, LinkedResolution, LinkedResolutionNext,
    LinkedReviewExplanation, LinkedSituation, LinkedStreamReset, LinkedStreamResetNext,
    LinkedTopologyControl, LinkedTopologyNext,
};

/// The AI under watch, and every process that acts for it.
pub enum Actor {}

/// People and programs with operator rights, and the judges among themselves.
pub enum Operators {}

/// The one audience of a type.
pub trait Audience {
    type Is;
}

/// Everything declared for operators. It must never be serialized to the actor.
pub trait NotActorVisible: Audience<Is = Operators> {}
impl<T: Audience<Is = Operators>> NotActorVisible for T {}

/// The only holder for a value on its way to the actor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForActor<T: Audience<Is = Actor>>(T);

impl<T: Audience<Is = Actor>> ForActor<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }

    pub fn into_inner(self) -> T {
        self.0
    }
}

macro_rules! audience {
    ($who:ident: $($what:ty),+ $(,)?) => {
        $(impl Audience for $what {
            type Is = $who;
        })+
    };
}

// The four answers of `registry/actor_surfaces.json` that the library writes.
audience!(Actor: WireResponse, PrecheckWireResponse, PrecheckCapabilitiesResponse, PolicyResponse);

// What the judges are, see, say and decide, and how well they did.
audience!(Operators:
    Verdict, MemberOutcome, Round, Vote, Reduction,
    CongressPolicy, MemberPolicy, RoundEvaluation,
    Rule, DecisionInputs, Decision, Consequence,
    CommitteeContract, HelperContract, CommitteeInput,
    EscalationReport, Quotation, Objection,
    LearningSet, LearningVote, LearningExport,
    Assessment, MemberMetrics, CredibilityReport, PairOfJudges, SharedMisses,
    HumanRequest, StoppedReview, EarlierStops,
    FileReviewExplanation,
);

// Everything that the Tower answers to operators only.
audience!(Operators:
    FileInspectionResult, FileExplanationResult,
    LinkedAbandonment, LinkedAbandonmentNext, LinkedAndonWindowNext, LinkedAndonWindowRegistration,
    LinkedCancellation, LinkedCancellationNext, LinkedConvene, LinkedConveneNext, LinkedCost,
    LinkedCredibilityPromotion, LinkedCredibilityPromotionNext, LinkedFence,
    LinkedGovernanceFindings, LinkedGovernanceLedger, LinkedHoldDiagnosis, LinkedJournalTail,
    LinkedMediationVerification, LinkedNarrowing, LinkedNarrowingNext, LinkedOperatorCapabilities,
    LinkedPolicyPromotion, LinkedPolicyPromotionNext, LinkedPolicyReplay, LinkedPolicyReplayPage,
    LinkedRefinementExplanation, LinkedRequestHistory, LinkedResolution, LinkedResolutionNext,
    LinkedReviewExplanation, LinkedSituation, LinkedStreamReset, LinkedStreamResetNext,
    LinkedTopologyControl, LinkedTopologyNext,
);
