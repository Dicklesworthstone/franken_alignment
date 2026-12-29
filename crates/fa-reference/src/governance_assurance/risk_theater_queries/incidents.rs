//! Replayable governance incidents derived from accepted control-history cuts.
//!
//! This monitor consumes the actual typed mutation feed accepted by QueryEngine;
//! callers cannot submit incident scores or acknowledgements. It has no native
//! authority or actor port. Source authenticity remains caller-declared.
//! Losing a proof withdraws its current support, never silently closes an
//! incident or proves the control system clean. Restoring exact source records
//! reopens the same scoped incident with a new episode.

use super::{HistoryFrontier, QueryEngine, QueryError, QueryFinding, QueryPolicy, QuerySnapshot};
use crate::address_resolver::{Address, Noun};
use crate::audience::{Audience, Operators};
use crate::governance_assurance::RiskTheaterFamily;
use std::collections::BTreeMap;

pub const MAX_RISK_INCIDENTS: usize = 512;
pub const MAX_RISK_INCIDENT_EVENTS: usize = 4096;
pub const MAX_RISK_INCIDENT_SUPPORT_REFERENCES: usize = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentSupportState {
    Supported,
    /// The current query no longer supplies this proof. family_complete must
    /// still be consulted; withdrawal is not an authorized incident closure.
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentChange {
    Opened,
    SupportChanged,
    Withdrawn,
    Reopened,
    CompletenessChanged,
}

/// One stable identity per family/subject/reason in an immutable query policy.
/// Proof alternatives remain separate; their support sets are never flattened
/// into a fictitious single proof. When unsupported, last_supported_findings
/// is historical evidence only, qualified by last_supported_sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskIncident {
    pub address: Address,
    pub family: RiskTheaterFamily,
    pub subject: Address,
    pub reason: &'static str,
    pub opened_at: u64,
    pub episode: u64,
    pub state: IncidentSupportState,
    pub family_complete: bool,
    pub last_supported_sequence: u64,
    pub last_supported_findings: Vec<QueryFinding>,
}

impl Audience for RiskIncident {
    type Is = Operators;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncidentEvent {
    pub ordinal: u64,
    pub sequence: u64,
    pub change: IncidentChange,
    pub incident: RiskIncident,
}

impl Audience for IncidentEvent {
    type Is = Operators;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncidentUpdate {
    pub query: QuerySnapshot,
    pub events: Vec<IncidentEvent>,
}

impl Audience for IncidentUpdate {
    type Is = Operators;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    family: RiskTheaterFamily,
    subject: Address,
    reason: &'static str,
}

/// An all-or-nothing query + incident boundary. Retained source history is the
/// recovery input; replay reconstructs identical identities, episodes and event
/// ordinals. It is not a second writable incident journal or a native incident
/// closure capability. All retained-history limits are lifetime limits.
#[derive(Clone, Debug)]
pub struct IncidentMonitor {
    engine: QueryEngine,
    incidents: BTreeMap<Key, RiskIncident>,
    events: Vec<IncidentEvent>,
    support_references: usize,
}

impl IncidentMonitor {
    pub fn new(policy: QueryPolicy) -> Result<Self, QueryError> {
        Ok(Self {
            engine: QueryEngine::new(policy)?,
            incidents: BTreeMap::new(),
            events: Vec::new(),
            support_references: 0,
        })
    }

    pub fn policy(&self) -> &QueryPolicy {
        self.engine.policy()
    }

    pub fn source_history(&self) -> &[HistoryFrontier] {
        self.engine.source_history()
    }

    pub fn incidents(&self) -> impl Iterator<Item = &RiskIncident> {
        self.incidents.values()
    }

    pub fn events(&self) -> &[IncidentEvent] {
        &self.events
    }

    pub fn snapshot(&self, sequence: u64) -> Result<QuerySnapshot, QueryError> {
        self.engine.snapshot(sequence)
    }

    /// Re-run the independent exact weighted-relation verifier. This checks
    /// generated tuple arithmetic, not source authenticity or semantic truth.
    pub fn verify_kernel(&self) -> Result<(), QueryError> {
        self.engine.verify_kernel().map(|_| ())
    }

    pub fn restore(policy: QueryPolicy, history: &[HistoryFrontier]) -> Result<Self, QueryError> {
        let mut restored = Self::new(policy)?;
        for frontier in history {
            restored.apply_frontier(frontier)?;
        }
        Ok(restored)
    }

    pub fn apply_frontier(
        &mut self,
        frontier: &HistoryFrontier,
    ) -> Result<IncidentUpdate, QueryError> {
        // The existing query engine bounds and validates the source. Keeping a
        // candidate engine here also makes a later incident-capacity refusal
        // atomic with respect to the source frontier and its provenance spine.
        let mut engine = self.engine.clone();
        let query = engine.apply_frontier(frontier)?;
        let sequence = query.sequence();
        let mut current: BTreeMap<Key, Vec<QueryFinding>> = BTreeMap::new();
        for family in query.families() {
            for finding in &family.findings {
                current
                    .entry(Key {
                        family: finding.family,
                        subject: finding.subject.clone(),
                        reason: finding.reason,
                    })
                    .or_default()
                    .push(finding.clone());
            }
        }
        for alternatives in current.values_mut() {
            alternatives.sort_by(|left, right| left.support.cmp(&right.support));
            alternatives.dedup();
        }

        let mut incidents = self.incidents.clone();
        let mut changes = Vec::new();
        for (key, incident) in &mut incidents {
            let complete = query.family(key.family).complete;
            let prior_complete = incident.family_complete;
            incident.family_complete = complete;
            let change = if let Some(findings) = current.remove(key) {
                let change = if incident.state == IncidentSupportState::Unsupported {
                    incident.episode = incident
                        .episode
                        .checked_add(1)
                        .ok_or(QueryError::ArithmeticOverflow)?;
                    Some(IncidentChange::Reopened)
                } else if incident.last_supported_findings != findings {
                    Some(IncidentChange::SupportChanged)
                } else if prior_complete != complete {
                    Some(IncidentChange::CompletenessChanged)
                } else {
                    None
                };
                incident.state = IncidentSupportState::Supported;
                incident.last_supported_sequence = sequence;
                incident.last_supported_findings = findings;
                change
            } else if incident.state == IncidentSupportState::Supported {
                incident.state = IncidentSupportState::Unsupported;
                Some(IncidentChange::Withdrawn)
            } else if prior_complete != complete {
                Some(IncidentChange::CompletenessChanged)
            } else {
                None
            };
            if let Some(change) = change {
                changes.push((change, incident.clone()));
            }
        }
        if incidents
            .len()
            .checked_add(current.len())
            .is_none_or(|count| count > MAX_RISK_INCIDENTS)
        {
            return Err(QueryError::ResourceLimit);
        }
        for (key, findings) in current {
            let ordinal = incidents.len() as u64 + 1;
            let scope = self.policy().scope();
            let address = Address::new(
                scope.tenant.clone(),
                Noun::Incident,
                format!(
                    "risk-{}-{}-{}-{}-{ordinal}",
                    scope.id.len(),
                    scope.id,
                    scope.generation.ok_or(QueryError::InvalidPolicy)?,
                    self.policy().generation()
                ),
                Some(self.policy().generation()),
            )
            .map_err(|_| QueryError::InvalidPolicy)?;
            let incident = RiskIncident {
                address,
                family: key.family,
                subject: key.subject.clone(),
                reason: key.reason,
                opened_at: sequence,
                episode: 1,
                state: IncidentSupportState::Supported,
                family_complete: query.family(key.family).complete,
                last_supported_sequence: sequence,
                last_supported_findings: findings,
            };
            changes.push((IncidentChange::Opened, incident.clone()));
            incidents.insert(key, incident);
        }

        if self
            .events
            .len()
            .checked_add(changes.len())
            .is_none_or(|count| count > MAX_RISK_INCIDENT_EVENTS)
        {
            return Err(QueryError::ResourceLimit);
        }
        let mut support_references = self.support_references;
        let mut events = Vec::with_capacity(changes.len());
        for (change, incident) in changes {
            for finding in &incident.last_supported_findings {
                support_references = support_references
                    .checked_add(finding.support.len())
                    .ok_or(QueryError::ResourceLimit)?;
            }
            if support_references > MAX_RISK_INCIDENT_SUPPORT_REFERENCES {
                return Err(QueryError::ResourceLimit);
            }
            events.push(IncidentEvent {
                ordinal: (self.events.len() + events.len() + 1) as u64,
                sequence,
                change,
                incident,
            });
        }
        self.engine = engine;
        self.incidents = incidents;
        self.events.extend(events.iter().cloned());
        self.support_references = support_references;
        Ok(IncidentUpdate { query, events })
    }
}
