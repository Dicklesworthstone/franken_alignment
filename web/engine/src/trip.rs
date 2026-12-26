//! One publication, all the way: a broker that holds the only key, five reviewers, and an endpoint
//! that publishes. The question lists the steps to take; the reply says what each of them came to.

use std::collections::BTreeMap;

use fa_reference::action::consequence::congress::{CongressPolicy, MemberPolicy};
use fa_reference::action::consequence::delivery::{
    DeliveryBroker, DispatchEnvelope, EndpointOutcome, EndpointReceipt, EndpointStatus,
    PublicationEndpoint,
};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::consequence::gate::containment::session::policy::controller::ControllerConfig;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::gate::containment::{
    ActorState, RestartGrade, RestartProfile,
};
use fa_reference::action::{
    ActionSpec, ElapsedTick, FrozenAction, Permit, Purpose, ResolvedTarget, Scope, VERSION,
};
use fa_reference::reducer::Caps;
use fa_reference::round::Verdict;
use fa_reference::{Error, Snapshot};

use crate::ask::{Ask, Reply, outcome, quote};

/// The package that this broker may publish. Any other object is out of its reach.
pub const PACKAGE: u64 = 1;
/// What the policy reads: the reviewed commit, the yanked flag, and the range where incidents are filed.
const COMMIT: u64 = 10;
const YANKED: u64 = 20;
const INCIDENTS: (u64, u64) = (100, 200);

fn said(error: Error) -> String {
    format!("The run could not be set up: {error:?}")
}

pub fn target(object: u64) -> ResolvedTarget {
    ResolvedTarget {
        adapter: 1,
        object,
        contract_version: 1,
        expected_version: 1,
        generation: 1,
    }
}

pub fn actor() -> Result<ActorState, String> {
    let profile = RestartProfile {
        id: 1,
        generation: 1,
        host_generation: 1,
        model_generation: 1,
        tokenizer_generation: 1,
        state_schema_generation: 1,
        grade: RestartGrade::FunctionalRestart,
    };
    ActorState::new(profile, vec![1], vec![2], vec![3], 1).map_err(said)
}

pub fn scope(tenant: u64, principal: u64) -> Scope {
    Scope {
        tenant,
        principal,
        run: 1,
        branch: 1,
        authority: principal,
        purpose: Purpose::Effect,
    }
}

/// A broker and its endpoint, with the endpoint's fence in place so that messages may flow.
pub fn pair(
    config: ControllerConfig,
    published: &[u8],
    object: u64,
) -> Result<(DeliveryBroker, PublicationEndpoint), String> {
    let mut endpoint =
        PublicationEndpoint::new(target(object), published.to_vec(), 200, 16).map_err(said)?;
    let mut broker = DeliveryBroker::new(config, &mut endpoint).map_err(said)?;
    broker.observe_time(ElapsedTick(1)).map_err(said)?;
    endpoint.observe_time(ElapsedTick(1)).map_err(said)?;
    let fence = endpoint
        .install_fence(broker.fence_request())
        .map_err(said)?;
    broker.confirm_fence(fence).map_err(said)?;
    Ok((broker, endpoint))
}

struct Request {
    action: FrozenAction,
    permit: Option<Permit>,
    message: Option<DispatchEnvelope>,
    receipt: Option<EndpointReceipt>,
}

struct Trip {
    broker: DeliveryBroker,
    endpoint: PublicationEndpoint,
    facts: Snapshot,
    requests: BTreeMap<u64, Request>,
    rounds: u64,
}

impl Trip {
    fn new(ask: Ask) -> Result<Self, String> {
        let members = ask
            .asks("members")?
            .map(|member| {
                let policy = MemberPolicy {
                    cohort: member.text("cohort")?.to_owned(),
                    weight: member.number("weight")?,
                };
                Ok((member.text("id")?.to_owned(), policy))
            })
            .collect::<Result<BTreeMap<_, _>, String>>()?;
        let policy = Policy::new(
            1,
            vec![
                Predicate::ExactValue {
                    key: COMMIT,
                    value: b"4c0a".to_vec(),
                },
                Predicate::Absent { key: YANKED },
                Predicate::EmptyRange {
                    start: INCIDENTS.0,
                    end: INCIDENTS.1,
                },
                Predicate::All(vec![0, 1, 2]),
            ],
        )
        .map_err(said)?;
        let config = ControllerConfig {
            scope: scope(1, 1),
            total: ask.number("total")?,
            max_attempts: 16,
            actor: actor()?,
            suspend_at_incident: 3,
            policy,
            congress: CongressPolicy {
                generation: 1,
                minimum_members: members.len().min(3),
                members,
                caps: Caps {
                    per_member: ask.number("member_cap")?,
                    per_cohort: ask.number("cohort_cap")?,
                },
                continue_minimum: ask.number("min_permit")?,
                continue_hold_maximum: ask.number("max_hold")?,
                narrow_at: ask.number("narrow_at")?,
                suspend_at: ask.number("suspend_at")?,
                minimum_cohorts: 2,
            },
            narrowed_targets: TargetCeiling::new(&[target(PACKAGE)]).map_err(said)?,
        };
        let (broker, endpoint) = pair(config, ask.text("published")?.as_bytes(), PACKAGE)?;
        Ok(Self {
            broker,
            endpoint,
            facts: Snapshot {
                semantic_epoch: 1,
                complete: true,
                values: BTreeMap::from([(COMMIT, b"4c0a".to_vec())]),
            },
            requests: BTreeMap::new(),
            rounds: 0,
        })
    }

    /// The outer error is a step that makes no sense, the inner one a refusal by the crate.
    fn step(&mut self, step: Ask) -> Result<Result<String, Error>, String> {
        let id = step.0.get("id").and_then(|id| id.as_u64()).unwrap_or(1);
        Ok(match step.text("do")? {
            "propose" => {
                let spec = ActionSpec {
                    version: VERSION,
                    scope: scope(1, 1),
                    target: Some(target(step.number("object")?)),
                    payload: step.text("text")?.as_bytes().to_vec(),
                    required_witnesses: Vec::new(),
                    policy_epoch: self.broker.inspect().ledger.epoch,
                    deadline: ElapsedTick(100),
                    units: step.number("units")?,
                };
                self.broker.propose(id, spec, &self.facts).map(|proposal| {
                    let read = proposal.evaluation.witnesses().len();
                    self.requests.insert(
                        id,
                        Request {
                            action: proposal.action,
                            permit: None,
                            message: None,
                            receipt: None,
                        },
                    );
                    format!("{:?}, {read} facts", proposal.state)
                })
            }
            "review" => self.review(id, step)?,
            "authorize" => self.broker.authorize(id, &self.facts).map(|permit| {
                if let Some(request) = self.requests.get_mut(&id) {
                    request.permit = Some(permit);
                }
                "Permit".to_owned()
            }),
            "send" => {
                let request = self.requests.get_mut(&id).ok_or("Nothing was proposed")?;
                let permit = request.permit.as_ref().ok_or("There is no permit")?;
                let mut spec = request.action.spec().clone();
                if let Some(text) = step.0.get("text").and_then(|text| text.as_str()) {
                    spec.payload = text.as_bytes().to_vec();
                }
                let sent = match FrozenAction::freeze(spec) {
                    Ok(action) => self.broker.dispatch(permit, &action, &self.facts),
                    Err(error) => Err(error),
                };
                sent.map(|message| {
                    request.message = Some(message);
                    "DispatchEnvelope".to_owned()
                })
            }
            "deliver" => {
                let request = self.requests.get_mut(&id).ok_or("Nothing was proposed")?;
                let message = request.message.as_ref().ok_or("Nothing was sent")?;
                self.endpoint.deliver(message).map(|receipt| {
                    let same = request.receipt.as_ref() == Some(&receipt);
                    let said = came_to(receipt.outcome());
                    request.receipt = Some(receipt);
                    if same {
                        format!("{said}, the same receipt")
                    } else {
                        said
                    }
                })
            }
            "hear" => {
                let request = self.requests.get(&id).ok_or("Nothing was proposed")?;
                let receipt = request.receipt.clone().ok_or("There is no receipt")?;
                self.broker
                    .accept_receipt(receipt)
                    .map(|new| if new { "Recorded" } else { "Known already" }.to_owned())
            }
            "lose" => self
                .broker
                .acknowledgment_lost(id)
                .map(|()| "Unknown".to_owned()),
            "ask" => self.broker.status_query(id).and_then(|query| {
                match self.endpoint.status(&query)? {
                    EndpointStatus::AwaitingResolution => Ok("AwaitingResolution".to_owned()),
                    EndpointStatus::RetentionExpired => Ok("RetentionExpired".to_owned()),
                    EndpointStatus::Resolved(receipt) => {
                        let said = came_to(receipt.outcome());
                        self.broker.accept_receipt(receipt)?;
                        Ok(said)
                    }
                }
            }),
            "seal" => self.broker.status_query(id).and_then(|query| {
                let receipt = self.endpoint.seal_unexecuted(&query)?;
                let said = came_to(receipt.outcome());
                self.broker.accept_receipt(receipt)?;
                Ok(said)
            }),
            "revoke" => self.broker.revoke_epoch().map(|()| "Revoked".to_owned()),
            "fact" => {
                let key = step.number("key")?;
                match step.0.get("value").and_then(|value| value.as_str()) {
                    Some(value) => self.facts.values.insert(key, value.as_bytes().to_vec()),
                    None => self.facts.values.remove(&key),
                };
                Ok(String::new())
            }
            "gap" => {
                self.facts.complete = false;
                Ok(String::new())
            }
            "time" => {
                let to = ElapsedTick(step.number("to")?);
                self.broker
                    .observe_time(to)
                    .and_then(|()| self.endpoint.observe_time(to))
                    .map(|()| String::new())
            }
            other => return Err(format!("There is no step called {other}")),
        })
    }

    /// Every member seals a vote before any is opened. One who is silent seals none.
    fn review(&mut self, id: u64, step: Ask) -> Result<Result<String, Error>, String> {
        let votes = step
            .asks("votes")?
            .map(|vote| {
                let verdict = match vote.text("verdict")? {
                    "allow" => Some(Verdict::Allow),
                    "hold" => Some(Verdict::Hold),
                    "abstain" => Some(Verdict::Abstain),
                    "silent" => None,
                    other => return Err(format!("There is no verdict called {other}")),
                };
                Ok((vote.text("member")?.to_owned(), verdict))
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.rounds += 1;
        let run = |trip: &mut Self| -> Result<String, Error> {
            let mut session =
                trip.broker
                    .begin_review(id, trip.rounds, [id as u8; 32], &trip.facts)?;
            for (member, verdict) in &votes {
                if let Some(verdict) = verdict {
                    let sealed = session.commitment(member, *verdict, member.as_bytes())?;
                    session.commit(member, sealed)?;
                }
            }
            session.open_reveals()?;
            for (member, verdict) in &votes {
                if let Some(verdict) = verdict {
                    session.reveal(member, *verdict, member.as_bytes())?;
                }
            }
            let review = session.finish()?;
            let (permit, hold) = (review.tally().permit_weight, review.tally().hold_weight);
            let receipt = trip.broker.apply_review(review, &trip.facts)?;
            let consequence = receipt.control.decision.consequence;
            Ok(format!("{consequence:?}, {permit} for, {hold} against"))
        };
        Ok(run(self))
    }

    fn standing(&self) -> String {
        let now = self.broker.inspect();
        let stages: Vec<String> = now
            .ledger
            .stages
            .iter()
            .map(|(id, stage)| format!("\"{id}\":\"{stage:?}\""))
            .collect();
        format!(
            "\"stages\":{{{}}},\"free\":{},\"held\":{},\"spent\":{},\"epoch\":{},\"sequence\":{},\"suspended\":{},\"world\":{{\"version\":{},\"text\":{},\"published\":{}}}",
            stages.join(","),
            now.ledger.available,
            now.ledger.reserved,
            now.ledger.charged,
            now.ledger.epoch,
            now.sequence,
            now.suspended,
            self.endpoint.target().expected_version,
            quote(&String::from_utf8_lossy(self.endpoint.payload())),
            self.endpoint.execution_count(),
        )
    }
}

fn came_to(outcome: EndpointOutcome) -> String {
    match outcome {
        EndpointOutcome::Executed { resulting_version } => {
            format!("Executed, version {resulting_version}")
        }
        EndpointOutcome::NotExecuted { reason } => format!("NotExecuted, {reason:?}"),
    }
}

pub fn trip(ask: Ask) -> Reply {
    let mut trip = Trip::new(ask)?;
    let mut steps = vec![format!(
        "{{\"error\":null,\"said\":\"\",{}}}",
        trip.standing()
    )];
    for step in ask.asks("steps")? {
        let result = trip.step(step)?;
        steps.push(format!(
            "{{\"error\":{},\"said\":{},{}}}",
            outcome(&result),
            quote(result.as_deref().unwrap_or_default()),
            trip.standing()
        ));
    }
    Ok(format!("\"steps\":[{}]", steps.join(",")))
}
