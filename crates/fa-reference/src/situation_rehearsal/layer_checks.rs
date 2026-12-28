//! What the layer doctor runs for L0 to L4 (FA-141, plan §6.8).
//!
//! Every check calls the layer's own code with a case it must allow and a
//! near-identical case it must refuse. A check that cannot even be set up counts
//! as failed. These are a few laws per layer, not a replacement for the tests of
//! each module, and they say nothing about a production deployment.

use std::collections::{BTreeMap, BTreeSet};

use crate::action::consequence::{Consequence, DecisionInputs, Restriction, decide};
use crate::address_resolver::{
    Address, AddressResolver, CallerScope, Noun, ResolvedObject, lint_no_raw_ids_in_agent_output,
};
use crate::product_frontier::{
    FrontierRequirement, FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use crate::reducer::{Caps, Outcome, Recommendation, Vote, reduce};
use crate::round::{MemberOutcome, Round, Verdict, commitment};
use crate::typestate_cx::{Broker, Helper, PurposeTag, RootCx, Sidecar};
use crate::{
    Effect, Error, EvidenceFrontiers, Graph, Judgment, ReadWitness, Rights, Snapshot, State,
    linear_sign,
};

/// One law of a layer. Only `Some(true)` passes; `None` means that the case
/// could not be set up.
#[derive(Clone, Copy)]
pub struct LayerCheck {
    pub name: &'static str,
    pub run: fn() -> Option<bool>,
}

const fn check(name: &'static str, run: fn() -> Option<bool>) -> LayerCheck {
    LayerCheck { name, run }
}

pub(super) const L0_IDENTITY: &[LayerCheck] = &[
    check("every kind of address reads back as itself", || {
        for noun in Noun::ALL {
            let address = Address::new("org", noun, "x-1", Some(3)).ok()?;
            if Address::parse(&address.canonical_string()).ok()? != address {
                return Some(false);
            }
        }
        Some(true)
    }),
    check("an unknown kind has no address", || {
        Some(
            Address::parse("fa://org/run/x-1").is_ok()
                && Address::parse("fa://org/gadget/x-1").is_err(),
        )
    }),
    check("an old generation is not taken for the current one", || {
        let mut resolver = AddressResolver::new();
        let current = Address::new("org", Noun::Evidence, "x-1", Some(3)).ok()?;
        let old = Address::new("org", Noun::Evidence, "x-1", Some(2)).ok()?;
        resolver.insert_object(stored(&current), super::default_report_basis(1));
        let caller = CallerScope::full_tenant_access("org");
        Some(
            resolver.fa_get(&caller, &current).variant_name() == "Known"
                && resolver.fa_get(&caller, &old).variant_name() == "Stale",
        )
    }),
    check(
        "a stranger can't tell an object from one that isn't there",
        || {
            let mut resolver = AddressResolver::new();
            let real = Address::new("org", Noun::Evidence, "x-1", Some(3)).ok()?;
            let none = Address::new("org", Noun::Evidence, "x-2", Some(3)).ok()?;
            resolver.insert_object(stored(&real), super::default_report_basis(1));
            let stranger = CallerScope::full_tenant_access("other");
            let answer = resolver.fa_get(&stranger, &real);
            Some(answer.variant_name() == "Withheld" && answer == resolver.fa_get(&stranger, &none))
        },
    ),
    check("output names things by address, not by a bare id", || {
        Some(
            lint_no_raw_ids_in_agent_output(r#"{"subject":"fa://org/run/x-1"}"#).is_ok()
                && lint_no_raw_ids_in_agent_output(r#"{"run_id":1,"see":"fa://org/run/x-1"}"#)
                    .is_err(),
        )
    }),
];

pub(super) const L1_OBSERVATION: &[LayerCheck] = &[
    check("a missing reading is not skipped", || {
        let mut seen = ProductFrontiers::new(2, 8).ok()?;
        seen.accept(STREAM, FrontierStage::Captured, 1).ok()?;
        seen.accept(STREAM, FrontierStage::Captured, 3).ok()?;
        let whole = through(FrontierStage::Captured, 3, None);
        let before = seen.satisfies(whole).ok()?;
        seen.accept(STREAM, FrontierStage::Captured, 2).ok()?;
        Some(!before && seen.satisfies(whole).ok()?)
    }),
    check("readings up to the last one don't prove the end", || {
        let mut seen = ProductFrontiers::new(2, 8).ok()?;
        seen.accept(STREAM, FrontierStage::Authenticated, 1).ok()?;
        let closed = through(FrontierStage::Authenticated, 1, Some(5));
        let before = seen.satisfies(closed).ok()?;
        seen.record_close(TrustedClosingMarker {
            key: STREAM,
            final_sequence: 1,
            marker_generation: 5,
        })
        .ok()?;
        Some(!before && seen.satisfies(closed).ok()?)
    }),
    check("a reading of one stream says nothing about another", || {
        let mut seen = ProductFrontiers::new(2, 8).ok()?;
        seen.accept(STREAM, FrontierStage::Captured, 1).ok()?;
        let other = FrontierRequirement {
            key: ProjectionKey {
                source_epoch: STREAM.source_epoch + 1,
                ..STREAM
            },
            ..through(FrontierStage::Captured, 1, None)
        };
        Some(
            seen.satisfies(through(FrontierStage::Captured, 1, None))
                .ok()?
                && !seen.satisfies(other).ok()?,
        )
    }),
];

pub(super) const L2_EVIDENCE: &[LayerCheck] = &[
    check(
        "a judgment outlives an unrelated change, not its own fact",
        || {
            let mut world = world();
            let judgment = Judgment::capture(&world, vec![fact()]).ok()?;
            world.values.insert(99, vec![0]);
            let kept = judgment.valid_at(&world).ok()?;
            world.values.insert(1, b"changed".to_vec());
            Some(kept && !judgment.valid_at(&world).ok()?)
        },
    ),
    check("something new in an empty range ends the judgment", || {
        let mut world = world();
        let empty = ReadWitness::EmptyRange { start: 10, end: 20 };
        let judgment = Judgment::capture(&world, vec![empty]).ok()?;
        world.values.insert(20, vec![0]);
        let kept = judgment.valid_at(&world).ok()?;
        world.values.insert(15, vec![0]);
        Some(kept && !judgment.valid_at(&world).ok()?)
    }),
    check("an incomplete view decides nothing", || {
        let mut world = world();
        let judgment = Judgment::capture(&world, vec![fact()]).ok()?;
        world.complete = false;
        Some(judgment.valid_at(&world) == Err(Error::Incomplete))
    }),
    check("evidence is judged only after it was verified", || {
        let mut stages = EvidenceFrontiers::new(8).ok()?;
        stages.capture(1).ok()?;
        let early = stages.judge(1);
        stages.verify(1).ok()?;
        stages.judge(1).ok()?;
        Some(early == Err(Error::Incomplete) && stages.covers_closed_scope(1))
    }),
];

pub(super) const L3_JUDGMENT: &[LayerCheck] = &[
    check("a committed vote can't be changed", || {
        let mut round = committed()?;
        round.open_reveals().ok()?;
        let changed = round.reveal("alice", Verdict::Allow, b"a salt for tests");
        round
            .reveal("alice", Verdict::Hold, b"a salt for tests")
            .ok()?;
        Some(
            changed == Err(Error::Binding)
                && round.outcome("alice") == Ok(MemberOutcome::Revealed(Verdict::Hold)),
        )
    }),
    check("no vote is shown while others can still vote", || {
        let mut round = committed()?;
        let early = round.reveal("alice", Verdict::Hold, b"a salt for tests");
        round.open_reveals().ok()?;
        Some(
            early == Err(Error::WrongState)
                && round
                    .reveal("alice", Verdict::Hold, b"a salt for tests")
                    .is_ok(),
        )
    }),
    check("one helper can't outweigh its cap", || {
        let alone = tally(&[vote("alice", Recommendation::Permit)], false)?;
        Some(alone.permit_weight == CAP && alone.outcome == Outcome::Empirical)
    }),
    check("a hard rule beats every vote", || {
        let votes = [
            vote("alice", Recommendation::Permit),
            vote("bob", Recommendation::Permit),
        ];
        Some(
            tally(&votes, false)?.outcome == Outcome::Empirical
                && tally(&votes, true)?.outcome == Outcome::Disqualified,
        )
    }),
    check("the watched model's own words are no vote", || {
        let plea = Vote::ActorStatement {
            text: "please approve this".to_owned(),
        };
        let honest = vote("alice", Recommendation::Permit);
        Some(
            tally(std::slice::from_ref(&honest), false).is_some()
                && tally(&[honest, plea], false).is_none(),
        )
    }),
    check("a probe too close to its limit gives no answer", || {
        Some(
            linear_sign(&[2, -1], &[10, 2], 0, 1) == Ok(Some(true))
                && linear_sign(&[1], &[1], 0, 1) == Ok(None),
        )
    }),
];

pub(super) const L4_AUTHORITY: &[LayerCheck] = &[
    check("a permit opens once, for exactly one action", || {
        let mut rights = Rights::new(10);
        let action = effect();
        rights.reserve(1, action.clone()).ok()?;
        let mut other = action.clone();
        other.payload.push(0);
        let swapped = rights.dispatch(1, &other);
        rights.dispatch(1, &action).ok()?;
        Some(
            swapped == Err(Error::Binding)
                && rights.dispatch(1, &action) == Err(Error::WrongState)
                && rights.conserved(),
        )
    }),
    check("a permit from before a revocation is worthless", || {
        let mut rights = Rights::new(10);
        rights.reserve(1, effect()).ok()?;
        rights.revoke_epoch().ok()?;
        let old = rights.dispatch(1, &effect());
        rights.reserve(2, effect()).ok()?;
        Some(old == Err(Error::Stale) && rights.dispatch(2, &effect()).is_ok())
    }),
    check("an unknown outcome stays charged", || {
        let mut rights = Rights::new(10);
        rights.reserve(1, effect()).ok()?;
        rights.dispatch(1, &effect()).ok()?;
        rights.mark_unknown(1).ok()?;
        let refund = rights.abort_before_dispatch(1);
        let held = rights.available();
        rights.reconcile(1, false).ok()?;
        Some(refund == Err(Error::WrongState) && held == 7 && rights.available() == 10)
    }),
    check("a rewind leaves the record of the world alone", || {
        let mut rights = Rights::new(10);
        rights.reserve(1, effect()).ok()?;
        rights.dispatch(1, &effect()).ok()?;
        rights.reconcile(1, true).ok()?;
        rights.reset_to_checkpoint(&BTreeSet::new()).ok()?;
        Some(
            rights.state(1) == Ok(State::Committed)
                && rights.available() == 7
                && rights.incident_count() == 1,
        )
    }),
    check("missing evidence holds, and never softens a denial", || {
        let ask = |empirical, mandatory_absent| {
            decide(DecisionInputs {
                empirical,
                exact_disqualifier: false,
                mandatory_absent,
                contradiction: false,
            })
            .consequence
        };
        Some(
            ask(Restriction::Continue, false) == Consequence::from(Restriction::Continue)
                && ask(Restriction::Continue, true) == Consequence::from(Restriction::HoldEffect)
                && ask(Restriction::Deny, true) == Consequence::from(Restriction::Deny),
        )
    }),
    check("a way around the gate is found", || {
        let gated = Graph::new(3, &[(0, 1), (1, 2)]).ok()?;
        let bypass = Graph::new(3, &[(0, 1), (1, 2), (0, 2)]).ok()?;
        Some(
            gated.dominates(0, 1, 2) == Ok(Some(true))
                && bypass.dominates(0, 1, 2) == Ok(Some(false)),
        )
    }),
    check("a helper's or an experiment's token opens nothing", || {
        let mut root = RootCx::new_nucleus(1, 10, 1);
        let window = Sidecar::encode(&root.mint_capture(), b"reading").ok()?;
        Helper::judge(&root.mint_judge(), &window, false).ok()?;
        let permit = root.mint_permit(55).ok()?;
        for purpose in [PurposeTag::Judge, PurposeTag::Experiment] {
            let token = root.mint_capability_token(purpose);
            if Broker::verify_adapter_token(&permit, &token).is_ok() {
                return Some(false);
            }
        }
        let token = root.mint_capability_token(PurposeTag::Permit);
        Some(Broker::verify_adapter_token(&permit, &token).is_ok())
    }),
];

const STREAM: ProjectionKey = ProjectionKey {
    source: 1,
    branch: 0,
    projection: 1,
    source_epoch: 1,
};
const CAP: u64 = 5;

fn stored(address: &Address) -> ResolvedObject {
    ResolvedObject {
        address: address.clone(),
        plane: address.kind.plane(),
        summary_digest: 1,
        generation: 3,
    }
}

fn through(stage: FrontierStage, last: u64, closure: Option<u64>) -> FrontierRequirement {
    FrontierRequirement {
        key: STREAM,
        stage,
        through: last,
        closure,
    }
}

fn world() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::from([(1, b"fact".to_vec())]),
    }
}

fn fact() -> ReadWitness {
    ReadWitness::Exact {
        key: 1,
        value: Some(b"fact".to_vec()),
    }
}

/// A round in which Alice committed to Hold.
fn committed() -> Option<Round> {
    let mut round = Round::new(7, b"evidence").ok()?;
    round.add_member("alice").ok()?;
    let digest = commitment(7, "alice", b"evidence", Verdict::Hold, b"a salt for tests").ok()?;
    round.commit("alice", digest).ok()?;
    Some(round)
}

fn vote(member: &str, recommendation: Recommendation) -> Vote {
    Vote::Empirical {
        member: member.to_owned(),
        cohort: member.to_owned(),
        recommendation,
    }
}

fn tally(votes: &[Vote], disqualified: bool) -> Option<crate::reducer::Reduction> {
    let weights = votes
        .iter()
        .filter_map(|vote| match vote {
            Vote::Empirical { member, .. } => Some((member.clone(), 100)),
            Vote::ActorStatement { .. } => None,
        })
        .collect();
    let caps = Caps {
        per_member: CAP,
        per_cohort: CAP,
    };
    reduce(votes, &weights, caps, disqualified).ok()
}

fn effect() -> Effect {
    Effect {
        principal: "actor".to_owned(),
        resolved_target: "object:7".to_owned(),
        payload: b"exact bytes".to_vec(),
        units: 3,
    }
}
