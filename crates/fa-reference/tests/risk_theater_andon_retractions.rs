//! Exact source corrections for original Andon opening provenance.
//! These histories exercise reference observations, not native authority.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use fa_reference::action::consequence::Consequence;
use fa_reference::address_resolver::{Address, Noun};
use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    AndonFact, AuditFact, ConsequenceFact, CoverageFact, ExtendedQueryPolicy, HistoryChange,
    HistoryFact, HistoryFrontier, HistoryRecord, IncidentClosureMode, IncidentDisposition,
    MediationLevel, QueryEngine, QueryError, QueryPolicy, QuerySnapshot,
};

const FAMILY: RiskTheaterFamily = RiskTheaterFamily::AndonClosureMode;

fn address(kind: Noun, id: &str) -> Address {
    Address::new("test", kind, id, Some(1)).unwrap()
}

fn owner() -> Address {
    address(Noun::Helper, "independent-evaluator")
}

fn record(kind: Noun, id: &str, occurred_at: u64, fact: HistoryFact) -> HistoryRecord {
    HistoryRecord {
        scope: address(Noun::Run, "run"),
        address: address(kind, id),
        occurred_at,
        fact,
    }
}

fn new_engine() -> QueryEngine {
    QueryEngine::new(
        QueryPolicy::new(address(Noun::Run, "run"), 7, owner(), 8, 2)
            .unwrap()
            .with_extended(ExtendedQueryPolicy::default())
            .unwrap(),
    )
    .unwrap()
}

fn accept(engine: &mut QueryEngine, changes: Vec<HistoryChange>) -> QuerySnapshot {
    let sequence = engine.source_history().len() as u64 + 1;
    let snapshot = engine
        .apply_frontier(&HistoryFrontier {
            sequence,
            closed: true,
            changes,
        })
        .expect("complete exact source boundary");
    assert_eq!(engine.verify_kernel().unwrap(), *snapshot.kernel());
    snapshot
}

fn advance(engine: &mut QueryEngine, records: &[HistoryRecord], through: u64) -> QuerySnapshot {
    for sequence in engine.source_history().len() as u64 + 1..=through {
        accept(
            engine,
            records
                .iter()
                .filter(|record| record.occurred_at == sequence)
                .cloned()
                .map(HistoryChange::Insert)
                .collect(),
        );
    }
    engine.snapshot(through).unwrap()
}

fn reject(engine: &mut QueryEngine, changes: Vec<HistoryChange>, error: QueryError) {
    let sequence = engine.source_history().len() as u64 + 1;
    let previous = engine.snapshot(sequence - 1).unwrap();
    let history = engine.source_history().to_vec();
    assert_eq!(
        engine.apply_frontier(&HistoryFrontier {
            sequence,
            closed: true,
            changes,
        }),
        Err(error)
    );
    assert_eq!(engine.source_history(), history);
    assert_eq!(engine.snapshot(sequence - 1).unwrap(), previous);
    assert_eq!(engine.verify_kernel().unwrap(), *previous.kernel());
    assert!(engine.snapshot(sequence).is_err());
}

fn selected(records: &[HistoryRecord], id: &str) -> HistoryRecord {
    records
        .iter()
        .find(|record| record.address.id == id)
        .unwrap()
        .clone()
}

fn incident(id: &str, at: u64, opened_by: &str) -> HistoryRecord {
    record(
        Noun::Incident,
        id,
        at,
        HistoryFact::Andon(AndonFact::Incident {
            window: address(Noun::Ledger, "window"),
            opened_by: address(Noun::Evidence, opened_by),
        }),
    )
}

fn open_disposition(id: &str, at: u64, original: &str) -> HistoryRecord {
    record(
        Noun::Observation,
        id,
        at,
        HistoryFact::Andon(AndonFact::Disposition {
            incident: address(Noun::Incident, original),
            state: IncidentDisposition::Open,
        }),
    )
}

/// Allowance two, original confirmation order A/B/C, and original opening B.
/// C arrives after the incident and cannot become its historical opening.
fn sources(mode: Option<IncidentClosureMode>) -> Vec<HistoryRecord> {
    let mut records = vec![record(
        Noun::Ledger,
        "window",
        1,
        HistoryFact::Andon(AndonFact::Window {
            start: 2,
            end: 5,
            false_stops_allowed: 2,
            cost_per_stop: u64::MAX,
        }),
    )];
    for (name, occurrence, confirmation) in [("a", 2, 5), ("b", 3, 6), ("c", 4, 7)] {
        let round = format!("round-{name}");
        records.push(record(
            Noun::Round,
            &round,
            occurrence,
            HistoryFact::Consequence(ConsequenceFact::Round {
                effect_family: "tool.write".to_owned(),
                helper_generation: address(Noun::Helper, "helper"),
                policy_generation: address(Noun::Policy, "policy"),
                consequence: Consequence::HoldEffect,
                canary: None,
            }),
        ));
        records.push(record(
            Noun::Evidence,
            name,
            confirmation,
            HistoryFact::Andon(AndonFact::FalseStop {
                window: address(Noun::Ledger, "window"),
                round: address(Noun::Round, &round),
                evaluator: owner(),
            }),
        ));
    }
    records.push(incident("incident", 6, "b"));
    if let Some(mode) = mode {
        records.push(record(
            Noun::Consequence,
            "close-authority",
            8,
            HistoryFact::Andon(AndonFact::Authorization {
                incident: address(Noun::Incident, "incident"),
                mode,
            }),
        ));
        records.push(record(
            Noun::Receipt,
            "closed",
            9,
            HistoryFact::Andon(AndonFact::Closure {
                incident: address(Noun::Incident, "incident"),
                mode,
                authorization: address(Noun::Consequence, "close-authority"),
            }),
        ));
        records.push(record(
            Noun::Observation,
            "disposition",
            10,
            HistoryFact::Andon(AndonFact::Disposition {
                incident: address(Noun::Incident, "incident"),
                state: IncidentDisposition::Closed {
                    closure: address(Noun::Receipt, "closed"),
                },
            }),
        ));
    } else {
        records.push(open_disposition("disposition", 10, "incident"));
    }
    records
}

fn incomplete(snapshot: &QuerySnapshot) {
    assert!(!snapshot.family(FAMILY).complete);
    assert!(snapshot.family(FAMILY).findings.is_empty());
    assert_eq!(snapshot.kernel().scores[&FAMILY], 0);
    assert!(snapshot.kernel().supports.is_empty());
}

#[test]
fn withdrawing_an_earlier_confirmation_retracts_the_finding_without_moving_its_opening() {
    let records = sources(Some(IncidentClosureMode::Roster));
    let mut engine = new_engine();
    let original = advance(&mut engine, &records, 10);
    assert!(original.family(FAMILY).complete);
    assert_eq!(original.family(FAMILY).findings.len(), 1);
    let first = selected(&records, "a");
    incomplete(&accept(
        &mut engine,
        vec![HistoryChange::Retract(first.clone())],
    ));
    incomplete(&accept(&mut engine, Vec::new()));
    let restored = accept(&mut engine, vec![HistoryChange::Insert(first)]);
    assert_eq!(restored.family(FAMILY), original.family(FAMILY));
}

#[test]
fn exact_opening_round_window_and_incident_sources_can_be_withdrawn_and_restored() {
    for id in ["b", "round-a", "window", "incident"] {
        let records = sources(Some(IncidentClosureMode::Roster));
        let mut engine = new_engine();
        let original = advance(&mut engine, &records, 10);
        let source = selected(&records, id);
        incomplete(&accept(
            &mut engine,
            vec![HistoryChange::Retract(source.clone())],
        ));
        incomplete(&accept(&mut engine, Vec::new()));
        let restored = accept(&mut engine, vec![HistoryChange::Insert(source)]);
        assert_eq!(restored.family(FAMILY), original.family(FAMILY));
    }
}

#[test]
fn withdrawing_a_later_confirmation_preserves_the_original_crossing_and_remaining_support() {
    let records = sources(Some(IncidentClosureMode::Roster));
    let mut engine = new_engine();
    let original = advance(&mut engine, &records, 10);
    let later = selected(&records, "c");
    let corrected = accept(&mut engine, vec![HistoryChange::Retract(later.clone())]);
    assert!(corrected.family(FAMILY).complete);
    assert_eq!(corrected.family(FAMILY).findings.len(), 1);
    assert_eq!(
        corrected.family(FAMILY).findings[0].subject,
        address(Noun::Incident, "incident")
    );
    let expected: BTreeSet<_> = original.family(FAMILY).findings[0]
        .support
        .iter()
        .filter(|id| {
            **id != address(Noun::Evidence, "c") && **id != address(Noun::Round, "round-c")
        })
        .cloned()
        .collect();
    assert_eq!(
        corrected.family(FAMILY).findings[0]
            .support
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>(),
        expected
    );
    let restored = accept(&mut engine, vec![HistoryChange::Insert(later)]);
    assert_eq!(restored.family(FAMILY), original.family(FAMILY));
}

#[test]
fn opening_provenance_is_retained_for_open_evidence_closed_and_policy_closed_incidents() {
    for mode in [
        None,
        Some(IncidentClosureMode::Evidence),
        Some(IncidentClosureMode::Policy),
    ] {
        let records = sources(mode);
        let mut engine = new_engine();
        let original = advance(&mut engine, &records, 10);
        assert!(original.family(FAMILY).complete);
        assert!(original.family(FAMILY).findings.is_empty());
        let first = selected(&records, "a");
        incomplete(&accept(
            &mut engine,
            vec![HistoryChange::Retract(first.clone())],
        ));
        let restored = accept(&mut engine, vec![HistoryChange::Insert(first)]);
        assert_eq!(restored.family(FAMILY), original.family(FAMILY));
    }
}

#[test]
fn fresh_wrong_openings_still_refuse_after_an_unrelated_source_withdrawal() {
    for opening in ["a", "c"] {
        let mut records = sources(None);
        records.retain(|record| {
            !matches!(
                &record.fact,
                HistoryFact::Andon(AndonFact::Incident { .. } | AndonFact::Disposition { .. })
            )
        });
        let unrelated = record(
            Noun::Observation,
            "unrelated-audit",
            1,
            HistoryFact::Audit(AuditFact::Scheduled {
                effect_family: "audit".to_owned(),
                required_units: 1,
                due_at: 30,
            }),
        );
        records.push(unrelated.clone());
        let mut engine = new_engine();
        advance(&mut engine, &records, 7);
        accept(&mut engine, vec![HistoryChange::Retract(unrelated)]);
        reject(
            &mut engine,
            vec![HistoryChange::Insert(incident("fresh", 9, opening))],
            QueryError::InvalidReference,
        );
        accept(
            &mut engine,
            vec![HistoryChange::Insert(incident("fresh", 9, "b"))],
        );
        let valid = accept(
            &mut engine,
            vec![HistoryChange::Insert(open_disposition(
                "fresh-open",
                10,
                "fresh",
            ))],
        );
        assert!(valid.family(FAMILY).complete);
    }
}

fn malformed_coverage(at: u64) -> Vec<HistoryRecord> {
    let mut records = Vec::new();
    for id in ["prior-coverage", "next-coverage"] {
        records.push(record(
            Noun::Profile,
            id,
            at,
            HistoryFact::Coverage(CoverageFact::State {
                effect_family: "tool.write".to_owned(),
                mediation: MediationLevel::Brokered,
                capture_contract: address(Noun::Profile, "capture"),
                channels: BTreeSet::new(),
            }),
        ));
    }
    // Individually valid records, but an unordered same-boundary state pair:
    // coverage evaluation fails AFTER Andon has validated its candidate opening.
    records.push(record(
        Noun::Consequence,
        "coverage-change",
        at,
        HistoryFact::Coverage(CoverageFact::Change {
            effect_family: "tool.write".to_owned(),
            previous: address(Noun::Profile, "prior-coverage"),
            current: address(Noun::Profile, "next-coverage"),
            authorization: None,
        }),
    ));
    records
}

#[test]
fn rejected_later_predicate_cannot_install_an_opening_provenance_exception() {
    let mut records = sources(None);
    records.retain(|record| {
        !matches!(
            &record.fact,
            HistoryFact::Andon(AndonFact::Incident { .. } | AndonFact::Disposition { .. })
        )
    });
    let mut engine = new_engine();
    advance(&mut engine, &records, 7);
    let candidate = incident("candidate", 8, "b");
    let mut changes = vec![HistoryChange::Insert(candidate.clone())];
    changes.extend(malformed_coverage(8).into_iter().map(HistoryChange::Insert));
    reject(&mut engine, changes, QueryError::InvalidReference);
    // If the failed candidate retained provenance, it would incorrectly excuse
    // the absent A and accept this fresh, unvalidated early opening as unknown.
    reject(
        &mut engine,
        vec![
            HistoryChange::Retract(selected(&records, "a")),
            HistoryChange::Insert(candidate.clone()),
        ],
        QueryError::InvalidReference,
    );
    accept(&mut engine, vec![HistoryChange::Insert(candidate)]);
    let valid = accept(
        &mut engine,
        vec![HistoryChange::Insert(open_disposition(
            "candidate-open",
            9,
            "candidate",
        ))],
    );
    assert!(valid.family(FAMILY).complete);
}

#[test]
fn missing_opening_support_cannot_hide_an_observed_reopening_of_a_closed_incident() {
    let records = sources(Some(IncidentClosureMode::Roster));
    let mut engine = new_engine();
    let original = advance(&mut engine, &records, 10);
    let first = selected(&records, "a");
    reject(
        &mut engine,
        vec![
            HistoryChange::Retract(first.clone()),
            HistoryChange::Insert(open_disposition("reopened", 11, "incident")),
        ],
        QueryError::ConflictingRecord,
    );
    incomplete(&accept(
        &mut engine,
        vec![HistoryChange::Retract(first.clone())],
    ));
    let restored = accept(&mut engine, vec![HistoryChange::Insert(first)]);
    assert_eq!(restored.family(FAMILY), original.family(FAMILY));
}

#[test]
fn accepted_source_history_replay_reconstructs_provenance_through_incomplete_frontiers() {
    let records = sources(Some(IncidentClosureMode::Roster));
    let mut original = new_engine();
    let complete = advance(&mut original, &records, 10);
    let first = selected(&records, "a");
    incomplete(&accept(
        &mut original,
        vec![HistoryChange::Retract(first.clone())],
    ));
    let pending = accept(&mut original, Vec::new());
    let mut replay = new_engine();
    for frontier in original.source_history() {
        replay
            .apply_frontier(frontier)
            .expect("replay original accepted source boundary");
    }
    assert_eq!(replay.snapshot(12).unwrap(), pending);
    let restored = accept(&mut original, vec![HistoryChange::Insert(first.clone())]);
    let replayed = accept(&mut replay, vec![HistoryChange::Insert(first)]);
    assert_eq!(replayed, restored);
    assert_eq!(restored.family(FAMILY), complete.family(FAMILY));
}

#[test]
fn restoring_an_earlier_confirmation_cannot_hide_a_changed_original_crossing() {
    let mut records = sources(None);
    records.retain(|record| {
        !matches!(
            &record.fact,
            HistoryFact::Andon(AndonFact::Incident { .. } | AndonFact::Disposition { .. })
        )
    });
    let mut engine = new_engine();
    advance(&mut engine, &records, 5);
    let first = selected(&records, "a");
    accept(
        &mut engine,
        vec![
            HistoryChange::Retract(first.clone()),
            HistoryChange::Insert(selected(&records, "b")),
        ],
    );
    accept(
        &mut engine,
        vec![
            HistoryChange::Insert(selected(&records, "c")),
            HistoryChange::Insert(incident("remaining-opening", 7, "c")),
        ],
    );
    let known = accept(
        &mut engine,
        vec![HistoryChange::Insert(open_disposition(
            "remaining-open",
            8,
            "remaining-opening",
        ))],
    );
    assert!(known.family(FAMILY).complete);
    reject(
        &mut engine,
        vec![HistoryChange::Insert(first)],
        QueryError::InvalidReference,
    );
    let unchanged = accept(&mut engine, Vec::new());
    assert_eq!(unchanged.family(FAMILY), known.family(FAMILY));
}

#[test]
fn a_missing_pinned_confirmation_does_not_hide_an_observed_earlier_crossing() {
    let mut records = sources(None);
    for source in &mut records {
        match source.address.id.as_str() {
            "a" => source.occurred_at = 6,
            "b" | "incident" => source.occurred_at = 8,
            "c" => source.occurred_at = 9,
            _ => {}
        }
    }
    for (confirmation, round_id, original_round, at) in [
        ("d", "round-d", "round-a", 5),
        ("e", "round-e", "round-b", 7),
    ] {
        let mut round = selected(&records, original_round);
        round.address = address(Noun::Round, round_id);
        records.push(round);
        records.push(record(
            Noun::Evidence,
            confirmation,
            at,
            HistoryFact::Andon(AndonFact::FalseStop {
                window: address(Noun::Ledger, "window"),
                round: address(Noun::Round, round_id),
                evaluator: owner(),
            }),
        ));
    }
    let mut engine = new_engine();
    for sequence in 1..=10 {
        let mut changes: Vec<_> = records
            .iter()
            .filter(|record| record.occurred_at == sequence)
            .cloned()
            .map(HistoryChange::Insert)
            .collect();
        // Each earlier confirmation was genuinely observed then withdrawn
        // before A/B first established the original incident at boundary eight.
        if sequence == 6 {
            changes.push(HistoryChange::Retract(selected(&records, "d")));
        }
        if sequence == 8 {
            changes.push(HistoryChange::Retract(selected(&records, "e")));
        }
        accept(&mut engine, changes);
    }
    let known = engine.snapshot(10).unwrap();
    assert!(known.family(FAMILY).complete);
    reject(
        &mut engine,
        vec![
            HistoryChange::Retract(selected(&records, "a")),
            HistoryChange::Insert(selected(&records, "d")),
            HistoryChange::Insert(selected(&records, "e")),
        ],
        QueryError::InvalidReference,
    );
    // D/E's restored crossing before B is a contradiction, whereas A's exact
    // withdrawal alone only leaves insufficient original support for B.
    incomplete(&accept(
        &mut engine,
        vec![HistoryChange::Retract(selected(&records, "a"))],
    ));
    let restored = accept(
        &mut engine,
        vec![HistoryChange::Insert(selected(&records, "a"))],
    );
    assert_eq!(restored.family(FAMILY), known.family(FAMILY));
}

fn closure_authority(
    id: &str,
    at: u64,
    original: &str,
    mode: IncidentClosureMode,
) -> HistoryRecord {
    record(
        Noun::Consequence,
        id,
        at,
        HistoryFact::Andon(AndonFact::Authorization {
            incident: address(Noun::Incident, original),
            mode,
        }),
    )
}

fn closure(
    id: &str,
    at: u64,
    original: &str,
    authority: &str,
    mode: IncidentClosureMode,
) -> HistoryRecord {
    record(
        Noun::Receipt,
        id,
        at,
        HistoryFact::Andon(AndonFact::Closure {
            incident: address(Noun::Incident, original),
            mode,
            authorization: address(Noun::Consequence, authority),
        }),
    )
}

fn closed_disposition(id: &str, at: u64, original: &str, closed: &str) -> HistoryRecord {
    record(
        Noun::Observation,
        id,
        at,
        HistoryFact::Andon(AndonFact::Disposition {
            incident: address(Noun::Incident, original),
            state: IncidentDisposition::Closed {
                closure: address(Noun::Receipt, closed),
            },
        }),
    )
}

fn retract_named(records: &[HistoryRecord], names: &[&str]) -> Vec<HistoryChange> {
    names
        .iter()
        .map(|name| HistoryChange::Retract(selected(records, name)))
        .collect()
}

#[test]
fn withdrawing_terminal_evidence_cannot_restore_an_earlier_known_open_state() {
    for mode in [
        IncidentClosureMode::Roster,
        IncidentClosureMode::Evidence,
        IncidentClosureMode::Policy,
    ] {
        let mut records = sources(Some(mode));
        records.push(open_disposition("earlier-open", 7, "incident"));
        let mut engine = new_engine();
        let original = advance(&mut engine, &records, 10);
        assert!(original.family(FAMILY).complete);
        let terminal = ["disposition", "closed", "close-authority"];
        incomplete(&accept(&mut engine, retract_named(&records, &terminal)));
        incomplete(&accept(&mut engine, Vec::new()));
        // The exact authority and closure can be restored incrementally, but
        // the historical Open remains superseded until the final source returns.
        for id in ["close-authority", "closed"] {
            incomplete(&accept(
                &mut engine,
                vec![HistoryChange::Insert(selected(&records, id))],
            ));
        }
        let restored = accept(
            &mut engine,
            vec![HistoryChange::Insert(selected(&records, "disposition"))],
        );
        assert_eq!(restored.family(FAMILY), original.family(FAMILY));
    }
}

#[test]
fn terminal_reopening_refuses_after_or_alongside_withdrawal_of_the_entire_lifecycle() {
    for mode in [
        IncidentClosureMode::Roster,
        IncidentClosureMode::Evidence,
        IncidentClosureMode::Policy,
    ] {
        for same_boundary in [false, true] {
            let records = sources(Some(mode));
            let mut engine = new_engine();
            let original = advance(&mut engine, &records, 10);
            let terminal = ["incident", "close-authority", "closed", "disposition"];
            let mut changes = retract_named(&records, &terminal);
            let at = if same_boundary {
                11
            } else {
                incomplete(&accept(&mut engine, changes));
                changes = Vec::new();
                12
            };
            changes.push(HistoryChange::Insert(open_disposition(
                "reopened-after-withdrawal",
                at,
                "incident",
            )));
            reject(&mut engine, changes, QueryError::ConflictingRecord);
            let corrected = if same_boundary {
                accept(&mut engine, Vec::new())
            } else {
                accept(
                    &mut engine,
                    terminal
                        .iter()
                        .map(|id| HistoryChange::Insert(selected(&records, id)))
                        .collect(),
                )
            };
            assert_eq!(corrected.family(FAMILY), original.family(FAMILY));
        }
    }
}

#[test]
fn a_withdrawn_closure_cannot_be_reissued_with_a_new_identity_or_mode() {
    for mode in [
        IncidentClosureMode::Roster,
        IncidentClosureMode::Evidence,
        IncidentClosureMode::Policy,
    ] {
        for same_boundary in [false, true] {
            let mut records = sources(Some(IncidentClosureMode::Roster));
            // A distinct, genuinely earlier authorization does not license
            // replacing the closure already observed for this incident.
            records.push(closure_authority("second-authority", 10, "incident", mode));
            let mut engine = new_engine();
            let original = advance(&mut engine, &records, 10);
            let mut changes = retract_named(&records, &["disposition", "closed"]);
            let at = if same_boundary {
                11
            } else {
                incomplete(&accept(&mut engine, changes));
                changes = Vec::new();
                12
            };
            changes.extend([
                HistoryChange::Insert(closure(
                    "replacement-closure",
                    at,
                    "incident",
                    "second-authority",
                    mode,
                )),
                HistoryChange::Insert(closed_disposition(
                    "replacement-disposition",
                    at,
                    "incident",
                    "replacement-closure",
                )),
            ]);
            reject(&mut engine, changes, QueryError::ConflictingRecord);
            let restored = if same_boundary {
                accept(&mut engine, Vec::new())
            } else {
                accept(
                    &mut engine,
                    vec![
                        HistoryChange::Insert(selected(&records, "closed")),
                        HistoryChange::Insert(selected(&records, "disposition")),
                    ],
                )
            };
            assert_eq!(restored.family(FAMILY), original.family(FAMILY));
        }
    }
}

#[test]
fn withdrawing_an_incident_never_frees_its_original_budget_window_for_an_alias() {
    for same_boundary in [false, true] {
        let records = sources(Some(IncidentClosureMode::Roster));
        let mut engine = new_engine();
        let original = advance(&mut engine, &records, 10);
        let terminal = ["incident", "disposition", "closed", "close-authority"];
        let mut changes = retract_named(&records, &terminal);
        let at = if same_boundary {
            11
        } else {
            incomplete(&accept(&mut engine, changes));
            changes = Vec::new();
            12
        };
        changes.push(HistoryChange::Insert(incident(
            "replacement-incident",
            at,
            "b",
        )));
        reject(&mut engine, changes, QueryError::ConflictingRecord);
        let restored = if same_boundary {
            accept(&mut engine, Vec::new())
        } else {
            accept(
                &mut engine,
                terminal
                    .iter()
                    .map(|id| HistoryChange::Insert(selected(&records, id)))
                    .collect(),
            )
        };
        assert_eq!(restored.family(FAMILY), original.family(FAMILY));
    }
}

#[test]
fn repeated_terminal_observations_require_the_latest_source_without_pinning_unused_history() {
    for repeated_at in [10, 11] {
        let mut records = sources(Some(IncidentClosureMode::Roster));
        records.push(open_disposition("earlier-open", 7, "incident"));
        records.push(closure_authority(
            "unused-authority",
            8,
            "incident",
            IncidentClosureMode::Evidence,
        ));
        let latest = closed_disposition("zz-latest", repeated_at, "incident", "closed");
        records.push(latest.clone());
        let mut engine = new_engine();
        let original = advance(&mut engine, &records, repeated_at);
        let proof = &original.family(FAMILY).findings[0].support;
        assert!(proof.contains(&latest.address));
        assert!(!proof.contains(&address(Noun::Observation, "disposition")));
        let corrected = accept(
            &mut engine,
            retract_named(
                &records,
                &["earlier-open", "disposition", "unused-authority"],
            ),
        );
        assert_eq!(corrected.family(FAMILY), original.family(FAMILY));
        incomplete(&accept(
            &mut engine,
            vec![HistoryChange::Retract(latest.clone())],
        ));
        // Restoring the superseded observation is permitted but cannot replace
        // the missing later source, even when their states are byte-identical.
        incomplete(&accept(
            &mut engine,
            vec![HistoryChange::Insert(selected(&records, "disposition"))],
        ));
        let restored = accept(&mut engine, vec![HistoryChange::Insert(latest)]);
        assert_eq!(restored.family(FAMILY), original.family(FAMILY));
    }
}

#[test]
fn withdrawn_terminal_facts_still_reject_later_known_causal_contradictions() {
    let records = sources(None);
    let mut engine = new_engine();
    advance(&mut engine, &records, 7);
    let closed = closure(
        "orphan-closure",
        8,
        "incident",
        "late-authority",
        IncidentClosureMode::Roster,
    );
    incomplete(&accept(
        &mut engine,
        vec![HistoryChange::Insert(closed.clone())],
    ));
    let disposition = closed_disposition("orphan-disposition", 9, "incident", "orphan-closure");
    incomplete(&accept(
        &mut engine,
        vec![HistoryChange::Insert(disposition.clone())],
    ));
    incomplete(&accept(
        &mut engine,
        vec![
            HistoryChange::Retract(closed.clone()),
            HistoryChange::Retract(disposition.clone()),
        ],
    ));
    // Previously the missing closure hid that this authorization was supplied
    // after the event it purports to authorize.
    reject(
        &mut engine,
        vec![HistoryChange::Insert(closure_authority(
            "late-authority",
            11,
            "incident",
            IncidentClosureMode::Roster,
        ))],
        QueryError::InvalidReference,
    );
    // Exact withdrawal remains reversible, but restoring an incomplete original
    // closure cannot conjure its missing earlier authority or a clean result.
    incomplete(&accept(
        &mut engine,
        vec![
            HistoryChange::Insert(closed),
            HistoryChange::Insert(disposition),
        ],
    ));
}

#[test]
fn failed_later_query_does_not_reserve_a_terminal_closure_identity() {
    let records = sources(None);
    let mut engine = new_engine();
    advance(&mut engine, &records, 10);
    accept(
        &mut engine,
        vec![HistoryChange::Insert(closure_authority(
            "authority",
            11,
            "incident",
            IncidentClosureMode::Roster,
        ))],
    );
    let mut failed = vec![
        HistoryChange::Insert(closure(
            "failed-closure",
            12,
            "incident",
            "authority",
            IncidentClosureMode::Roster,
        )),
        HistoryChange::Insert(closed_disposition(
            "failed-disposition",
            12,
            "incident",
            "failed-closure",
        )),
    ];
    failed.extend(
        malformed_coverage(12)
            .into_iter()
            .map(HistoryChange::Insert),
    );
    reject(&mut engine, failed, QueryError::InvalidReference);
    let accepted = accept(
        &mut engine,
        vec![
            HistoryChange::Insert(closure(
                "accepted-closure",
                12,
                "incident",
                "authority",
                IncidentClosureMode::Roster,
            )),
            HistoryChange::Insert(closed_disposition(
                "accepted-disposition",
                12,
                "incident",
                "accepted-closure",
            )),
        ],
    );
    assert!(accepted.family(FAMILY).complete);
    assert_eq!(accepted.family(FAMILY).findings.len(), 1);
    assert!(
        accepted.family(FAMILY).findings[0]
            .support
            .contains(&address(Noun::Receipt, "accepted-closure"))
    );
}

fn later_window_sources() -> Vec<HistoryRecord> {
    let mut records = sources(Some(IncidentClosureMode::Roster));
    let rename = |address: &mut Address| address.id = format!("later-{}", address.id);
    for record in &mut records {
        rename(&mut record.address);
        record.occurred_at += 10;
        match &mut record.fact {
            HistoryFact::Andon(fact) => match fact {
                AndonFact::Window { start, end, .. } => {
                    *start += 10;
                    *end += 10;
                }
                AndonFact::FalseStop { window, round, .. } => {
                    rename(window);
                    rename(round);
                }
                AndonFact::Incident { window, opened_by } => {
                    rename(window);
                    rename(opened_by);
                }
                AndonFact::Disposition { incident, state } => {
                    rename(incident);
                    if let IncidentDisposition::Closed { closure } = state {
                        rename(closure);
                    }
                }
                AndonFact::Closure {
                    incident,
                    authorization,
                    ..
                } => {
                    rename(incident);
                    rename(authorization);
                }
                AndonFact::Authorization { incident, .. } => rename(incident),
            },
            HistoryFact::Consequence(ConsequenceFact::Round { .. }) => {}
            _ => unreachable!("fixed Andon test source"),
        }
    }
    records
}

#[test]
fn terminal_withdrawal_preserves_other_incidents_and_replays_with_identical_current_proofs() {
    let mut records = sources(Some(IncidentClosureMode::Roster));
    records.extend(later_window_sources());
    let mut engine = new_engine();
    let original = advance(&mut engine, &records, 20);
    assert!(original.family(FAMILY).complete);
    assert_eq!(original.family(FAMILY).findings.len(), 2);
    let terminal = ["incident", "disposition", "closed", "close-authority"];
    let partial = accept(&mut engine, retract_named(&records, &terminal));
    assert!(!partial.family(FAMILY).complete);
    assert_eq!(partial.family(FAMILY).findings.len(), 1);
    let surviving = &partial.family(FAMILY).findings[0];
    assert_eq!(surviving.subject, address(Noun::Incident, "later-incident"));
    assert!(
        surviving
            .support
            .iter()
            .all(|id| id.id.starts_with("later-"))
    );
    let mut replay = new_engine();
    for frontier in engine.source_history() {
        let replayed = replay.apply_frontier(frontier).unwrap();
        assert_eq!(replay.verify_kernel().unwrap(), *replayed.kernel());
    }
    assert_eq!(replay.snapshot(21).unwrap(), partial);
    let restoration: Vec<_> = terminal
        .iter()
        .map(|id| HistoryChange::Insert(selected(&records, id)))
        .collect();
    let restored = accept(&mut engine, restoration.clone());
    let replayed = accept(&mut replay, restoration);
    assert_eq!(restored, replayed);
    assert_eq!(restored.family(FAMILY), original.family(FAMILY));
}
