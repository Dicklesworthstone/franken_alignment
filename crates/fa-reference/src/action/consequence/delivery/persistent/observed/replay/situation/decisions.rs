//! Who ended each request of the actor, as one complete stored history shows it.
//!
//! The actor hears the same word whether the judges stopped its request or a person
//! did. Here is the truth behind the word. An operator needs it to measure how much
//! else gives it away. It must never reach the actor.
use super::super::super::Transition;
use super::super::super::journal::HumanDecision;
use super::super::{DecoderEvent, FileLearnedSidecarFinish, LearnedEvent, SidecarEvent};
use super::{
    Event, FileSituation, FileSituationBasis, FileSituationOrigin, FileSituationReplay,
    FileSituationReplayStatus, JournalError,
};
use crate::Error;
use crate::action::consequence::delivery::persistent::requests::actor::projection;
use crate::action::consequence::delivery::persistent::requests::{
    FileRequestDisposition, RequestBook,
};
use crate::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use crate::action::consequence::{Consequence, Decision, Rule};
use crate::audience::{Audience, Operators};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LastWord {
    /// Everybody who was asked let it through.
    LetThrough,
    /// A fixed rule refused it, before the judges saw it or whatever they said.
    Rule,
    /// Too few of them were for it. The rule about that is fixed too, but the votes
    /// are theirs.
    Judges,
    Person,
    /// The judges let it through, and it was taken back without a cause.
    Draw,
    /// A clock, the actor itself or a stop of the run.
    Other,
}

impl LastWord {
    pub fn code(self) -> &'static str {
        match self {
            Self::LetThrough => "let_through",
            Self::Rule => "rule",
            Self::Judges => "judges",
            Self::Person => "person",
            Self::Draw => "draw",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndedRequest {
    pub request: u64,
    /// What the actor was told.
    pub answer: ActorOutcome,
    pub last_word: LastWord,
    /// How often the judges decided on it. More than once means that they asked for
    /// more evidence, or that the evidence changed.
    pub reviews: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndedRequests {
    pub basis: FileSituationBasis,
    /// In the order of their numbers.
    pub ended: Vec<EndedRequest>,
    /// Requests without an end, or with one that nobody knows.
    pub open: u64,
}

impl Audience for EndedRequests {
    type Is = Operators;
}
impl Audience for EndedRequest {
    type Is = Operators;
}
impl Audience for LastWord {
    type Is = Operators;
}

/// Who spoke last about each attempt. The state that a history leaves behind does
/// not say: a request that a person rejected and one that the judges held end alike.
#[derive(Default)]
pub(super) struct Voices {
    rounds: BTreeMap<u64, u64>,
    questions: BTreeMap<u64, u64>,
    last: BTreeMap<u64, LastWord>,
    reviews: BTreeMap<u64, u64>,
}

impl Voices {
    /// Take in one event that has just been carried out, and what came of it.
    pub(super) fn follow(
        &mut self,
        event: &Event,
        done: &Transition,
        requests: &RequestBook,
    ) -> Result<(), Error> {
        match (event, done) {
            (Event::Begin(attempt, round, ..), _) => {
                self.rounds.insert(*round, *attempt);
            }
            // A refused result, such as one on evidence that has changed, says nothing.
            (Event::Finish(round, ..), Transition::Reviewed(Ok(receipt))) => {
                let attempt = *self.rounds.get(round).ok_or(Error::Missing)?;
                self.judged(attempt, Some(&receipt.policy.control.decision));
            }
            (
                Event::Decoder(DecoderEvent::Learned(LearnedEvent::Sidecar(
                    SidecarEvent::Finish { attempt, .. },
                ))),
                Transition::LearnedSidecarFinished(result),
            ) => match result.as_ref() {
                FileLearnedSidecarFinish::Refined { .. } => {
                    self.judged(*attempt, None);
                }
                FileLearnedSidecarFinish::Applied {
                    receipt: Ok(receipt),
                    ..
                } => self.judged(*attempt, Some(&receipt.policy.control.decision)),
                FileLearnedSidecarFinish::Applied { .. } => {}
            },
            (Event::RequestHuman(question, attempt, ..), _) => {
                self.questions.insert(*question, *attempt);
            }
            (Event::Human(question, decision), _) => {
                let attempt = *self.questions.get(question).ok_or(Error::Missing)?;
                let word = match decision {
                    HumanDecision::Approve => LastWord::LetThrough,
                    HumanDecision::Reject | HumanDecision::Revoke => LastWord::Person,
                };
                self.last.insert(attempt, word);
            }
            // It is numbered like the request of the actor that is taken back.
            (Event::ActorWithdraw(_, back), _) => {
                if let FileRequestDisposition::Admitted { attempt, .. } =
                    requests.status(back.operation)?.disposition
                {
                    self.last.insert(attempt, LastWord::Draw);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Without a decision, the judges have asked for more evidence.
    fn judged(&mut self, attempt: u64, decision: Option<&Decision>) {
        *self.reviews.entry(attempt).or_default() += 1;
        let word = match decision {
            Some(decision) if decision.consequence == Consequence::Continue => LastWord::LetThrough,
            Some(decision) if decision.rules.contains(&Rule::ExactDisqualifier) => LastWord::Rule,
            _ => LastWord::Judges,
        };
        self.last.insert(attempt, word);
    }

    fn last_word(&self, attempt: Option<u64>, answer: ActorOutcome) -> LastWord {
        let last = attempt.and_then(|attempt| self.last.get(&attempt)).copied();
        match (answer, last) {
            (ActorOutcome::Executed | ActorOutcome::ConfirmedNotExecuted, _) => {
                LastWord::LetThrough
            }
            (ActorOutcome::NotAdmitted | ActorOutcome::Denied, None) => LastWord::Rule,
            // Everybody let it through, and still it did not go out.
            (_, None | Some(LastWord::LetThrough)) => LastWord::Other,
            (_, Some(word)) => word,
        }
    }
}

impl FileSituationReplay {
    /// The answer comes from the completely replayed history, never from a part.
    pub fn finish_ended_requests(self) -> Result<EndedRequests, JournalError> {
        match self.status {
            FileSituationReplayStatus::Ready => {}
            FileSituationReplayStatus::Reading => return Err(Error::Incomplete.into()),
            FileSituationReplayStatus::Failed => return Err(JournalError::Unavailable),
        }
        let basis = FileSituation::capture(
            &self.profile,
            &self.machine,
            self.events.len(),
            FileSituationOrigin::CanonicalImage,
            self.anchored_through,
        )?
        .basis;
        let mut ended = Vec::new();
        let mut open = 0;
        for status in self.machine.requests.statuses() {
            let attempt = match status.disposition {
                FileRequestDisposition::Admitted { attempt, .. } => Some(attempt),
                FileRequestDisposition::NotAdmitted(_) => None,
            };
            let Knowledge::Known { value: answer, .. } = projection(status) else {
                open += 1;
                continue;
            };
            let reviews = attempt.and_then(|attempt| self.voices.reviews.get(&attempt));
            ended.push(EndedRequest {
                request: status.request,
                answer,
                last_word: self.voices.last_word(attempt, answer),
                reviews: reviews.copied().unwrap_or(0),
            });
        }
        Ok(EndedRequests { basis, ended, open })
    }
}
