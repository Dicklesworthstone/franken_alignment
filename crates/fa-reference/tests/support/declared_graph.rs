//! A complete declared map for the planner, from pairs of nodes and prices.
use fa_reference::action::consequence::mediation::planning::EnforcerCost;
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, Channel, Completeness, Edge, Enforcer, GraphSpec, Node, NodeKind,
};
use fa_reference::action::{Purpose, ResolvedTarget, Scope};
use fa_reference::perimeter::{
    BypassDisposition, CredentialExposure, CredentialHolder, EffectFamilyRecord, Mediation,
    PerimeterScope, RouteRecord, ThreatClass, TrustDomain,
};

/// The nodes are 1 to `nodes`, the first one an actor and the last one a sink. A node with a
/// price is a gate, and all others are programs.
pub fn declared(
    nodes: u64,
    edges: &[(u64, u64)],
    prices: &[(u64, u64)],
) -> (AuthorityGraph, Vec<EnforcerCost>) {
    let node = |id| Node {
        id,
        kind: match id {
            1 => NodeKind::Actor,
            _ if id == nodes => NodeKind::Sink,
            _ if prices.iter().any(|(gate, _)| *gate == id) => NodeKind::Enforcer,
            _ => NodeKind::Process,
        },
    };
    let spec = GraphSpec {
        generation: 1,
        inventory_generation: 1,
        scope: Scope {
            tenant: 1,
            principal: 2,
            run: 3,
            branch: 4,
            authority: 5,
            purpose: Purpose::Effect,
        },
        target: ResolvedTarget {
            adapter: 10,
            object: 11,
            contract_version: 1,
            expected_version: 1,
            generation: 1,
        },
        family: EffectFamilyRecord {
            scope: PerimeterScope {
                tenant: 1,
                principal: 2,
                purpose: 1,
            },
            family: "publication".into(),
            trust_domains: vec![
                TrustDomain::Actor,
                TrustDomain::ObservationAndAnalysis,
                TrustDomain::Enforcement,
                TrustDomain::GovernanceAndInvestigation,
            ],
            credentials: vec![CredentialExposure {
                credential: "file-owner".into(),
                holder: CredentialHolder::Broker,
            }],
            routes: vec![RouteRecord {
                route: "publish".into(),
                threat: Some(ThreatClass::DirectCredentialOrEgress),
                mediation: Mediation::BrokeredEffects,
                bypass: BypassDisposition::Blocked,
            }],
            residual_nonclaims: vec!["Declared graph, not operating-system containment".into()],
        },
        completeness: Completeness::DeclaredComplete {
            inventory_generation: 1,
        },
        nodes: (1..=nodes).map(node).collect(),
        edges: (1..)
            .zip(edges)
            .map(|(id, &(from, to))| Edge {
                id,
                from,
                to,
                channel: Channel::Dispatch,
                route: "publish".into(),
                provenance: id,
            })
            .collect(),
        enforcers: prices
            .iter()
            .map(|&(node, _)| Enforcer {
                node,
                adapter: 10,
                contract_version: 1,
                generation: 1,
                provenance: node,
            })
            .collect(),
    };
    let costs = prices
        .iter()
        .map(|&(node, units)| EnforcerCost { node, units });
    (AuthorityGraph::new(spec).unwrap(), costs.collect())
}
