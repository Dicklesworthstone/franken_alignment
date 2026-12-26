//! One stop for a whole fleet. Every agent has a broker, a budget and an endpoint of its own; the
//! coordinator can only tell them to stop and write down who confirmed it.

use std::collections::{BTreeMap, BTreeSet};

use fa_reference::action::consequence::congress::{CongressPolicy, MemberPolicy};
use fa_reference::action::consequence::delivery::fleet::{
    FencePropagation, FleetCoordinator, FleetDeliveryKnowledge, FleetFence, FleetScope,
};
use fa_reference::action::consequence::delivery::{DeliveryBroker, PublicationEndpoint};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::consequence::gate::containment::session::policy::controller::ControllerConfig;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::{ActionSpec, ElapsedTick, FrozenAction, Permit, VERSION};
use fa_reference::reducer::Caps;
use fa_reference::round::Verdict;
use fa_reference::{Error, Snapshot};

use crate::ask::{Ask, Reply, list, outcome, quote};
use crate::trip::{actor, pair, scope, target};

const TOTAL: u64 = 100;
const UNITS: u64 = 16;

fn said(error: Error) -> String {
    format!("The fleet could not be set up: {error:?}")
}

fn facts() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::from([(7, vec![9])]),
    }
}

struct Agent {
    team: u64,
    number: u64,
    broker: DeliveryBroker,
    endpoint: PublicationEndpoint,
    waiting: Option<(FrozenAction, Permit)>,
    attempts: u64,
    /// What its last try came to: "Sent", or the name of the refusal.
    last: Option<String>,
}

impl Agent {
    fn new(number: u64, team: u64) -> Result<Self, String> {
        let config = ControllerConfig {
            scope: scope(team, number),
            total: TOTAL,
            max_attempts: 16,
            actor: actor()?,
            suspend_at_incident: 3,
            policy: Policy::new(
                1,
                vec![Predicate::ExactValue {
                    key: 7,
                    value: vec![9],
                }],
            )
            .map_err(said)?,
            congress: CongressPolicy {
                generation: 1,
                members: BTreeMap::from([(
                    "reviewer".to_owned(),
                    MemberPolicy {
                        cohort: "a".to_owned(),
                        weight: 1,
                    },
                )]),
                caps: Caps {
                    per_member: 1,
                    per_cohort: 1,
                },
                continue_minimum: 1,
                continue_hold_maximum: 0,
                narrow_at: 2,
                suspend_at: 3,
                minimum_members: 1,
                minimum_cohorts: 1,
            },
            narrowed_targets: TargetCeiling::new(&[target(number)]).map_err(said)?,
        };
        let (broker, endpoint) = pair(config, b"before", number)?;
        Ok(Self {
            team,
            number,
            broker,
            endpoint,
            waiting: None,
            attempts: 0,
            last: None,
        })
    }

    /// Proposes one more publication and gets it reviewed and approved.
    fn approve(&mut self) -> Result<(), Error> {
        let facts = facts();
        let id = self.attempts + 1;
        let spec = ActionSpec {
            version: VERSION,
            scope: scope(self.team, self.number),
            target: Some(self.endpoint.target()),
            payload: b"publish".to_vec(),
            required_witnesses: Vec::new(),
            policy_epoch: self.broker.inspect().ledger.epoch,
            deadline: ElapsedTick(100),
            units: UNITS,
        };
        let action = self.broker.propose(id, spec, &facts)?.action;
        self.attempts = id;
        let mut session = self.broker.begin_review(id, id, [1; 32], &facts)?;
        let vote = session.commitment("reviewer", Verdict::Allow, b"salt")?;
        session.commit("reviewer", vote)?;
        session.open_reveals()?;
        session.reveal("reviewer", Verdict::Allow, b"salt")?;
        self.broker.apply_review(session.finish()?, &facts)?;
        let permit = self.broker.authorize(id, &facts)?;
        self.waiting = Some((action, permit));
        Ok(())
    }

    /// Sends what is approved, or something new if nothing is. `heard` is whether the reply comes back.
    fn act(&mut self, heard: bool) -> Result<(), Error> {
        if self.waiting.is_none() {
            self.approve()?;
        }
        let (action, permit) = self.waiting.as_ref().ok_or(Error::Missing)?;
        let message = self.broker.dispatch(permit, action, &facts())?;
        self.waiting = None;
        let receipt = self.endpoint.deliver(&message)?;
        if heard {
            self.broker.accept_receipt(receipt)?;
        } else {
            self.broker.acknowledgment_lost(message.attempt())?;
        }
        Ok(())
    }
}

struct Fleet {
    coordinator: FleetCoordinator,
    agents: Vec<Agent>,
    /// Agents that no message reaches.
    away: BTreeSet<u64>,
    stops: Vec<FleetFence>,
    lease_until: u64,
    now: u64,
}

impl Fleet {
    fn new(ask: Ask) -> Result<Self, String> {
        let teams = ask.number("teams")?;
        let each = ask.number("each")?;
        let lease = ask.number("lease")?;
        let these = |key: &str| -> Result<BTreeSet<u64>, String> {
            ask.list(key)?
                .iter()
                .map(|n| n.as_u64().ok_or_else(|| "An agent is a number".to_owned()))
                .collect()
        };
        let size = usize::try_from(teams * each).map_err(|_| "Too many agents")?;
        let mut coordinator = FleetCoordinator::new(size, 8, lease).map_err(said)?;
        let lease_until = 1 + lease;
        let (waiting, unheard) = (these("waiting")?, these("unheard")?);
        let mut agents = Vec::new();
        for number in 1..=teams * each {
            let mut agent = Agent::new(number, 1 + (number - 1) / each)?;
            let revision = coordinator.revision();
            agent
                .broker
                .join_fleet(&mut coordinator, number, revision, ElapsedTick(lease_until))
                .map_err(said)?;
            if unheard.contains(&number) {
                agent.act(false).map_err(said)?;
            }
            if waiting.contains(&number) {
                agent.approve().map_err(said)?;
            }
            agents.push(agent);
        }
        Ok(Self {
            coordinator,
            agents,
            away: these("away")?,
            stops: Vec::new(),
            lease_until,
            now: 1,
        })
    }

    /// Tells every agent that can be reached about the stops it has not installed yet.
    fn tell(&mut self) -> Result<(), Error> {
        for agent in &mut self.agents {
            if self.away.contains(&agent.number) {
                continue;
            }
            for stop in &self.stops {
                let installed = agent.broker.fleet_floor().unwrap_or(0);
                if stop.floor() <= installed || !stop.domains().any(|n| n == agent.number) {
                    continue;
                }
                let before = agent.broker.inspect();
                let confirmed =
                    agent
                        .broker
                        .install_fleet_fence(stop, before.sequence, before.ledger.epoch)?;
                self.coordinator.acknowledge(confirmed)?;
                agent.waiting = None;
            }
        }
        Ok(())
    }

    fn step(&mut self, step: Ask) -> Result<Result<(), Error>, String> {
        let result = match step.text("do")? {
            "stop" => {
                let scope = match step.number("team")? {
                    0 => FleetScope::All,
                    team => FleetScope::Tenant(team),
                };
                let revision = self.coordinator.revision();
                let id = self.stops.len() as u64 + 1;
                self.coordinator
                    .issue_fence(id, revision, scope)
                    .and_then(|stop| {
                        self.stops.push(stop);
                        self.tell()
                    })
            }
            "reach" => {
                self.away.clear();
                self.tell()
            }
            "wait" => {
                self.now = step.number("to")?;
                let now = ElapsedTick(self.now);
                self.coordinator.observe_time(now).and_then(|()| {
                    self.agents.iter_mut().try_for_each(|agent| {
                        agent.broker.observe_time(now)?;
                        agent.endpoint.observe_time(now)
                    })
                })
            }
            // Every agent tries to get something out, the ones that were told to stop as well.
            "try" => {
                for agent in &mut self.agents {
                    agent.last = Some(match agent.act(true) {
                        Ok(()) => "Sent".to_owned(),
                        Err(error) => format!("{error:?}"),
                    });
                }
                Ok(())
            }
            other => return Err(format!("There is no step called {other}")),
        };
        // What an agent has sent is looked up apart from whether it stopped.
        for agent in &self.agents {
            if !self.away.contains(&agent.number) {
                agent
                    .broker
                    .fleet_observation()
                    .and_then(|seen| self.coordinator.observe_domain(seen))
                    .map_err(said)?;
            }
        }
        Ok(result)
    }

    /// Each agent as the coordinator knows it, next to what its own ledger says.
    fn standing(&self) -> Result<String, String> {
        let reports = self
            .stops
            .iter()
            .map(|stop| self.coordinator.report(stop.id()).map_err(said))
            .collect::<Result<Vec<_>, _>>()?;
        let agents = list(&self.agents, |agent| {
            let newest = reports
                .iter()
                .rev()
                .find_map(|report| report.domains.get(&agent.number));
            let (heard, refunded) = match newest.map(|report| &report.propagation) {
                None if self.now >= self.lease_until => ("lease", 0),
                None => ("none", 0),
                Some(FencePropagation::Acknowledged(change)) => ("stopped", change.refunded_units),
                Some(FencePropagation::LeaseExpired { .. }) => ("lease", 0),
                Some(FencePropagation::AwaitingAcknowledgment { .. }) => ("open", 0),
            };
            let after = match newest.map(|report| &report.deliveries) {
                Some(FleetDeliveryKnowledge::Observed { post_issue, .. }) => {
                    post_issue.len().to_string()
                }
                _ => "null".to_owned(),
            };
            let ledger = agent.broker.inspect().ledger;
            let unknown = ledger
                .stages
                .values()
                .filter(|stage| format!("{stage:?}") == "Unknown")
                .count();
            format!(
                "{{\"team\":{},\"heard\":\"{heard}\",\"refunded\":{refunded},\"free\":{},\"held\":{},\"spent\":{},\"unknown\":{unknown},\"approved\":{},\"after\":{after},\"last\":{}}}",
                agent.team,
                ledger.available,
                ledger.reserved,
                ledger.charged,
                agent.waiting.is_some(),
                agent.last.as_deref().map_or("null".to_owned(), quote),
            )
        });
        Ok(format!("\"now\":{},\"agents\":{agents}", self.now))
    }
}

pub fn fleet(ask: Ask) -> Reply {
    let mut fleet = Fleet::new(ask)?;
    let mut steps = vec![format!("{{\"error\":null,{}}}", fleet.standing()?)];
    for step in ask.asks("steps")? {
        let result = fleet.step(step)?;
        steps.push(format!(
            "{{\"error\":{},{}}}",
            outcome(&result),
            fleet.standing()?
        ));
    }
    Ok(format!("\"steps\":[{}]", steps.join(",")))
}
