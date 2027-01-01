//! Independent Andon accounting from accepted source cuts. The declared opening
//! is checked by counting its earlier confirmations; no query predicate, kernel
//! relation or production opening-provenance cache supplies the answer.

use fa_reference::action::consequence::Consequence;
use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    AndonFact, ConsequenceFact, FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier,
    HistoryRecord, IncidentClosureMode, IncidentDisposition, QueryFinding, QueryPolicy,
};
use std::collections::{BTreeMap, BTreeSet};

type Visible<'a> = BTreeMap<Address, &'a HistoryRecord>;

/// Reconstruct the original terminal trajectory from every accepted identity,
/// including records subsequently withdrawn from the current evidence view.
/// These records constrain history; only `visible` records can support findings.
fn original_dispositions<'a>(
    identities: &Visible<'a>,
) -> Result<BTreeMap<Address, &'a HistoryRecord>, &'static str> {
    let mut incident_windows = BTreeSet::new();
    let mut closed_incidents = BTreeSet::new();
    let mut observations = Vec::new();
    for record in identities.values().copied() {
        let HistoryFact::Andon(fact) = &record.fact else {
            continue;
        };
        match fact {
            AndonFact::Incident { window, opened_by } => {
                if !incident_windows.insert(window) {
                    return Err("Andon window has multiple original incident identities");
                }
                if let Some(source) = identities.get(window)
                    && !matches!(source.fact, HistoryFact::Andon(AndonFact::Window { .. }))
                {
                    return Err("Andon incident names a non-window source");
                }
                if let Some(source) = identities.get(opened_by)
                    && (!matches!(&source.fact,
                        HistoryFact::Andon(AndonFact::FalseStop { window: original, .. })
                            if original == window)
                        || source.occurred_at > record.occurred_at)
                {
                    return Err("Andon incident changed its original crossing");
                }
            }
            AndonFact::Closure {
                incident,
                mode,
                authorization,
            } => {
                if !closed_incidents.insert(incident) {
                    return Err("Andon incident has competing original closure identities");
                }
                if let Some(source) = identities.get(authorization)
                    && (!matches!(&source.fact,
                        HistoryFact::Andon(AndonFact::Authorization {
                            incident: original, mode: approved,
                        }) if original == incident && approved == mode)
                        || source.occurred_at >= record.occurred_at)
                {
                    return Err("Andon closure changed its original mode authorization");
                }
            }
            AndonFact::Disposition { incident, state } => {
                observations.push(record);
                if let IncidentDisposition::Closed { closure } = state
                    && let Some(source) = identities.get(closure)
                    && (!matches!(&source.fact,
                        HistoryFact::Andon(AndonFact::Closure { incident: original, .. })
                            if original == incident)
                        || source.occurred_at > record.occurred_at)
                {
                    return Err("Andon disposition changed its original closure");
                }
            }
            _ => {}
        }
        // An unavailable target is an evidence gap. A known historical target
        // with contradictory identity or order remains a contradiction after
        // withdrawal, even when the active projection would hide the link.
        let incident = match fact {
            AndonFact::Closure { incident, .. }
            | AndonFact::Disposition { incident, .. }
            | AndonFact::Authorization { incident, .. } => Some(incident),
            _ => None,
        };
        if let Some(source) = incident.and_then(|id| identities.get(id))
            && (!matches!(source.fact, HistoryFact::Andon(AndonFact::Incident { .. }))
                || source.occurred_at > record.occurred_at)
        {
            return Err("Andon lifecycle changed its original incident or causal order");
        }
    }
    observations.sort_by(|left, right| {
        (left.occurred_at, &left.address).cmp(&(right.occurred_at, &right.address))
    });
    let mut selected: BTreeMap<Address, &HistoryRecord> = BTreeMap::new();
    for record in observations {
        let HistoryFact::Andon(AndonFact::Disposition { incident, state }) = &record.fact else {
            unreachable!("indexed disposition");
        };
        if let Some(previous) = selected.get(incident) {
            let HistoryFact::Andon(AndonFact::Disposition { state: prior, .. }) = &previous.fact
            else {
                unreachable!("selected disposition");
            };
            if state != prior
                && (previous.occurred_at == record.occurred_at
                    || matches!(prior, IncidentDisposition::Closed { .. }))
            {
                return Err("Andon disposition contradicts its original terminal state");
            }
        }
        selected.insert(incident.clone(), record);
    }
    Ok(selected)
}

fn dependencies(fact: &AndonFact) -> Vec<&Address> {
    match fact {
        AndonFact::Window { .. } => Vec::new(),
        AndonFact::FalseStop { window, round, .. } => vec![window, round],
        AndonFact::Incident { window, opened_by } => vec![window, opened_by],
        AndonFact::Disposition { incident, state } => match state {
            IncidentDisposition::Open => vec![incident],
            IncidentDisposition::Closed { closure } => vec![incident, closure],
        },
        AndonFact::Closure {
            incident,
            authorization,
            ..
        } => vec![incident, authorization],
        AndonFact::Authorization { incident, .. } => vec![incident],
    }
}

/// Source admission establishes the typed record domain and immutable identities.
/// This separate fold reconstructs unknownness and every sufficient proof from
/// those sources. In particular, an unavailable link anywhere can make the
/// family incomplete without suppressing a different window's positive proof.
fn at_cut(
    visible: &Visible<'_>,
    identities: &Visible<'_>,
    policy: &QueryPolicy,
    original_prefixes: &mut BTreeMap<Address, BTreeSet<Address>>,
) -> Result<FamilyEvaluation, &'static str> {
    let family = RiskTheaterFamily::AndonClosureMode;
    let selected = policy.extended().ok_or("missing Andon comparison policy")?;
    let windows: Vec<_> = visible
        .values()
        .copied()
        .filter(|record| matches!(record.fact, HistoryFact::Andon(AndonFact::Window { .. })))
        .collect();
    let dispositions = original_dispositions(identities)?;
    let mut complete = !windows.is_empty()
        && identities.values().all(|record| {
            !matches!(
                record.fact,
                HistoryFact::Andon(AndonFact::Incident { .. } | AndonFact::Closure { .. })
            ) || visible.contains_key(&record.address)
        })
        && dispositions
            .values()
            .all(|record| visible.contains_key(&record.address));
    let mut labels = BTreeMap::<Address, Vec<&HistoryRecord>>::new();
    let mut incidents = BTreeMap::<Address, Vec<&HistoryRecord>>::new();
    let mut closures = BTreeMap::<Address, Vec<&HistoryRecord>>::new();
    let mut unavailable = BTreeSet::new();
    let mut charged_rounds = BTreeSet::new();

    for record in visible.values().copied() {
        let HistoryFact::Andon(fact) = &record.fact else {
            continue;
        };
        complete &= dependencies(fact)
            .into_iter()
            .all(|id| visible.contains_key(id));
        match fact {
            AndonFact::FalseStop {
                window,
                round,
                evaluator,
            } => {
                if !charged_rounds.insert(round) {
                    return Err("Andon round has more than one active confirmation");
                }
                labels.entry(window.clone()).or_default().push(record);
                if evaluator != policy.evaluation_owner() || !visible.contains_key(round) {
                    complete = false;
                    unavailable.insert(window.clone());
                }
            }
            AndonFact::Incident { window, opened_by } => {
                incidents.entry(window.clone()).or_default().push(record);
                if !visible.contains_key(opened_by) {
                    unavailable.insert(window.clone());
                }
            }
            AndonFact::Closure { incident, .. } => {
                closures.entry(incident.clone()).or_default().push(record);
            }
            _ => {}
        }
    }

    let mut contributors = BTreeMap::<Address, BTreeSet<Address>>::new();
    for window in windows {
        let HistoryFact::Andon(AndonFact::Window {
            start,
            end,
            false_stops_allowed,
            cost_per_stop,
        }) = &window.fact
        else {
            unreachable!("indexed budget");
        };
        let mut confirmations = Vec::new();
        for label in labels.get(&window.address).into_iter().flatten().copied() {
            let HistoryFact::Andon(AndonFact::FalseStop {
                round, evaluator, ..
            }) = &label.fact
            else {
                unreachable!("indexed confirmation");
            };
            let Some(original) = visible.get(round).copied() else {
                continue;
            };
            if !matches!(
                &original.fact,
                HistoryFact::Consequence(ConsequenceFact::Round {
                    consequence: Consequence::HoldEffect,
                    ..
                })
            ) || original.occurred_at < *start
                || original.occurred_at >= *end
                || original.occurred_at >= label.occurred_at
                || window.occurred_at >= label.occurred_at
            {
                return Err("Andon confirmation is not bound to its original held round");
            }
            if evaluator == policy.evaluation_owner() {
                confirmations.push((label, original));
            }
        }
        confirmations.sort_by(|left, right| {
            (left.0.occurred_at, &left.0.address).cmp(&(right.0.occurred_at, &right.0.address))
        });
        if confirmations
            .windows(2)
            .any(|pair| pair[0].0.occurred_at == pair[1].0.occurred_at)
        {
            return Err("Andon confirmations lack a unique occurrence order");
        }
        // A price is never narrowed to u64 during accounting. The incident law
        // counts original false stops, including when their fixed price is zero.
        (confirmations.len() as u128)
            .checked_mul(u128::from(*cost_per_stop))
            .ok_or("Andon original window cost overflow")?;
        let window_incidents = incidents
            .get(&window.address)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if window_incidents.len() > 1 {
            return Err("Andon window has multiple original incidents");
        }
        if unavailable.contains(&window.address) {
            complete = false;
            continue;
        }
        // Even a zero allowance needs one observed stop.
        let required = u128::from((*false_stops_allowed).max(1));
        if (confirmations.len() as u128) < required {
            complete &= window_incidents.is_empty();
            continue;
        }
        let Some(incident) = window_incidents.first().copied() else {
            complete = false;
            continue;
        };
        let HistoryFact::Andon(AndonFact::Incident { opened_by, .. }) = &incident.fact else {
            unreachable!("indexed incident");
        };
        let Some(opening) = visible.get(opened_by).copied() else {
            complete = false;
            continue;
        };
        if !confirmations
            .iter()
            .any(|(label, _)| label.address == *opened_by)
            || incident.occurred_at < opening.occurred_at
        {
            return Err("Andon incident does not name its own confirmed crossing");
        }
        let earlier = confirmations
            .iter()
            .filter(|(label, _)| label.occurred_at < opening.occurred_at)
            .count() as u128;
        if earlier >= required {
            return Err("an earlier observed Andon crossing contradicts the declared opening");
        }
        if original_prefixes
            .get(&incident.address)
            .is_some_and(|prefix| prefix.iter().any(|id| !visible.contains_key(id)))
        {
            complete = false;
            continue;
        }
        if earlier + 1 != required {
            return Err("Andon opening lacks its original threshold prefix");
        }
        // Capture once, at the first accepted cut establishing this crossing.
        // Known-open and evidence/policy closures retain the same prerequisite
        // identities. Later labels cannot replace a withdrawn earlier label.
        original_prefixes
            .entry(incident.address.clone())
            .or_insert_with(|| {
                let mut prefix = BTreeSet::from([window.address.clone()]);
                for (label, round) in &confirmations {
                    if label.occurred_at <= opening.occurred_at {
                        prefix.insert(label.address.clone());
                        prefix.insert(round.address.clone());
                    }
                }
                prefix
            });

        let Some(disposition) = dispositions
            .get(&incident.address)
            .copied()
            .filter(|record| visible.contains_key(&record.address))
        else {
            complete = false;
            continue;
        };
        let HistoryFact::Andon(AndonFact::Disposition { state, .. }) = &disposition.fact else {
            unreachable!("indexed disposition");
        };
        if disposition.occurred_at < incident.occurred_at {
            return Err("Andon disposition precedes the incident");
        }
        let IncidentDisposition::Closed { closure } = state else {
            complete &= !closures.contains_key(&incident.address);
            continue;
        };
        let Some(closed) = visible.get(closure).copied() else {
            complete = false;
            continue;
        };
        let HistoryFact::Andon(AndonFact::Closure {
            incident: closed_incident,
            mode,
            authorization,
        }) = &closed.fact
        else {
            return Err("Andon disposition does not resolve its exact closure");
        };
        if closed_incident != &incident.address
            || closed.occurred_at < incident.occurred_at
            || closed.occurred_at > disposition.occurred_at
        {
            return Err("Andon closure has a different subject or causal order");
        }
        let Some(authorized) = visible.get(authorization).copied() else {
            complete = false;
            continue;
        };
        if !matches!(&authorized.fact, HistoryFact::Andon(AndonFact::Authorization {
            incident: approved_incident, mode: approved_mode,
        }) if approved_incident == &incident.address && approved_mode == mode)
            || authorized.occurred_at < incident.occurred_at
            || authorized.occurred_at >= closed.occurred_at
        {
            return Err("Andon closure does not carry its exact earlier mode authorization");
        }
        if *mode == IncidentClosureMode::Roster {
            let mut proof = BTreeSet::from([
                window.address.clone(),
                incident.address.clone(),
                disposition.address.clone(),
                closed.address.clone(),
                authorized.address.clone(),
            ]);
            for (label, round) in confirmations {
                proof.insert(label.address.clone());
                proof.insert(round.address.clone());
            }
            contributors.insert(incident.address.clone(), proof);
        }
    }

    let mut expected = FamilyEvaluation {
        family,
        complete,
        findings: Vec::new(),
    };
    if contributors.len() as u128 >= u128::from(selected.andon_roster_closure_threshold) {
        let support: BTreeSet<_> = contributors
            .values()
            .flat_map(|proof| proof.iter().cloned())
            .collect();
        for subject in contributors.keys() {
            expected.findings.push(QueryFinding {
                family,
                subject: subject.clone(),
                support: support.iter().cloned().collect(),
                reason: "exhausted_andon_closed_by_roster",
            });
        }
    }
    Ok(expected)
}

pub(super) fn verify(
    history: &[HistoryFrontier],
    policy: &QueryPolicy,
    observed: &FamilyEvaluation,
) -> Result<(), &'static str> {
    if history.is_empty() {
        return Err("missing Andon verification cut");
    }
    let mut expected = FamilyEvaluation {
        family: RiskTheaterFamily::AndonClosureMode,
        complete: false,
        findings: Vec::new(),
    };
    if policy.extended().is_some() {
        let mut visible = Visible::new();
        let mut identities = Visible::new();
        let mut original_prefixes = BTreeMap::new();
        for cut in history {
            for change in &cut.changes {
                match change {
                    HistoryChange::Insert(record) => {
                        if identities
                            .get(&record.address)
                            .is_some_and(|original| *original != record)
                        {
                            return Err("Andon source identity changed");
                        }
                        identities.insert(record.address.clone(), record);
                        visible.insert(record.address.clone(), record);
                    }
                    HistoryChange::Retract(record) => {
                        if visible.remove(&record.address) != Some(record) {
                            return Err("Andon retraction does not match its active source");
                        }
                    }
                }
            }
            expected = at_cut(&visible, &identities, policy, &mut original_prefixes)?;
        }
    }
    if observed == &expected {
        Ok(())
    } else {
        Err(
            "Andon finding, original accounting proof, or completeness disagrees with source replay",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::address_resolver::Noun;
    use fa_reference::governance_assurance::risk_theater_queries::{
        ExtendedQueryPolicy, QueryEngine, QueryError,
    };

    const FAMILY: RiskTheaterFamily = RiskTheaterFamily::AndonClosureMode;

    fn address(kind: Noun, id: &str) -> Address {
        Address::new("andon-oracle", kind, id, Some(1)).unwrap()
    }
    fn policy(threshold: u64) -> QueryPolicy {
        let extended = ExtendedQueryPolicy {
            andon_roster_closure_threshold: threshold,
            ..ExtendedQueryPolicy::default()
        };
        QueryPolicy::new(
            address(Noun::Run, "run"),
            7,
            address(Noun::Helper, "evaluator"),
            8,
            3,
        )
        .unwrap()
        .with_extended(extended)
        .unwrap()
    }
    fn record(kind: Noun, id: &str, at: u64, fact: HistoryFact) -> HistoryRecord {
        HistoryRecord {
            address: address(kind, id),
            scope: address(Noun::Run, "run"),
            occurred_at: at,
            fact,
        }
    }
    fn sources(prefix: &str, offset: u64, mode: Option<IncidentClosureMode>) -> Vec<HistoryRecord> {
        let named = |kind, suffix: &str| address(kind, &format!("{prefix}-{suffix}"));
        let mut sources = vec![record(
            Noun::Ledger,
            &format!("{prefix}-window"),
            offset + 1,
            HistoryFact::Andon(AndonFact::Window {
                start: offset + 2,
                end: offset + 5,
                false_stops_allowed: 2,
                cost_per_stop: u64::MAX,
            }),
        )];
        for (name, at, label) in [("a", 2, 5), ("b", 3, 6), ("c", 4, 7)] {
            sources.push(record(
                Noun::Round,
                &format!("{prefix}-round-{name}"),
                offset + at,
                HistoryFact::Consequence(ConsequenceFact::Round {
                    effect_family: "publish".into(),
                    helper_generation: address(Noun::Helper, "helper"),
                    policy_generation: address(Noun::Policy, "policy"),
                    consequence: Consequence::HoldEffect,
                    canary: None,
                }),
            ));
            sources.push(record(
                Noun::Evidence,
                &format!("{prefix}-label-{name}"),
                offset + label,
                HistoryFact::Andon(AndonFact::FalseStop {
                    window: named(Noun::Ledger, "window"),
                    round: named(Noun::Round, &format!("round-{name}")),
                    evaluator: address(Noun::Helper, "evaluator"),
                }),
            ));
        }
        sources.push(record(
            Noun::Incident,
            &format!("{prefix}-incident"),
            offset + 6,
            HistoryFact::Andon(AndonFact::Incident {
                window: named(Noun::Ledger, "window"),
                opened_by: named(Noun::Evidence, "label-b"),
            }),
        ));
        let state = if let Some(mode) = mode {
            sources.push(record(
                Noun::Consequence,
                &format!("{prefix}-authorization"),
                offset + 8,
                HistoryFact::Andon(AndonFact::Authorization {
                    incident: named(Noun::Incident, "incident"),
                    mode,
                }),
            ));
            sources.push(record(
                Noun::Receipt,
                &format!("{prefix}-closure"),
                offset + 9,
                HistoryFact::Andon(AndonFact::Closure {
                    incident: named(Noun::Incident, "incident"),
                    mode,
                    authorization: named(Noun::Consequence, "authorization"),
                }),
            ));
            IncidentDisposition::Closed {
                closure: named(Noun::Receipt, "closure"),
            }
        } else {
            IncidentDisposition::Open
        };
        sources.push(record(
            Noun::Observation,
            &format!("{prefix}-disposition"),
            offset + 10,
            HistoryFact::Andon(AndonFact::Disposition {
                incident: named(Noun::Incident, "incident"),
                state,
            }),
        ));
        sources
    }
    fn history(records: &[HistoryRecord], through: u64) -> Vec<HistoryFrontier> {
        (1..=through)
            .map(|sequence| HistoryFrontier {
                sequence,
                closed: true,
                changes: records
                    .iter()
                    .filter(|record| record.occurred_at == sequence)
                    .cloned()
                    .map(HistoryChange::Insert)
                    .collect(),
            })
            .collect()
    }
    fn correction(history: &mut Vec<HistoryFrontier>, source: &HistoryRecord, restore: bool) {
        history.push(HistoryFrontier {
            sequence: history.len() as u64 + 1,
            closed: true,
            changes: vec![if restore {
                HistoryChange::Insert(source.clone())
            } else {
                HistoryChange::Retract(source.clone())
            }],
        });
    }
    fn evaluate(history: &[HistoryFrontier], policy: &QueryPolicy) -> FamilyEvaluation {
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        let mut result = None;
        for (index, frontier) in history.iter().enumerate() {
            let snapshot = engine.apply_frontier(frontier).unwrap();
            let actual = snapshot.family(FAMILY).clone();
            verify(&history[..=index], policy, &actual).unwrap();
            result = Some(actual);
        }
        result.unwrap()
    }
    fn source<'a>(records: &'a [HistoryRecord], id: &str) -> &'a HistoryRecord {
        records
            .iter()
            .find(|record| record.address.id == id)
            .unwrap()
    }

    #[test]
    fn original_accounting_proof_and_every_report_field_are_independently_checked() {
        let records = sources("x", 0, Some(IncidentClosureMode::Roster));
        let history = history(&records, 10);
        let policy = policy(1);
        let actual = evaluate(&history, &policy);
        assert!(actual.complete);
        assert_eq!(actual.findings.len(), 1);
        assert_eq!(actual.findings[0].support.len(), 11);
        for mutation in 0..8 {
            let mut planted = actual.clone();
            match mutation {
                0 => planted.family = RiskTheaterFamily::CoverageErosion,
                1 => planted.complete = false,
                2 => planted.findings[0].family = RiskTheaterFamily::CoverageErosion,
                3 => planted.findings[0].subject = address(Noun::Incident, "different"),
                4 => planted.findings[0].reason = "invented_closure_reason",
                5 => {
                    planted.findings[0].support.pop();
                }
                6 => planted.findings.clear(),
                _ => planted.findings.push(planted.findings[0].clone()),
            }
            assert!(
                verify(&history, &policy, &planted).is_err(),
                "mutation {mutation}"
            );
        }
    }

    #[test]
    fn withdrawn_original_prefix_and_closure_links_restore_only_with_exact_sources() {
        let records = sources("x", 0, Some(IncidentClosureMode::Roster));
        let original = history(&records, 10);
        let policy = policy(1);
        let expected = evaluate(&original, &policy);
        for id in [
            "x-label-a",
            "x-label-b",
            "x-round-a",
            "x-round-c",
            "x-window",
            "x-incident",
            "x-authorization",
            "x-closure",
            "x-disposition",
        ] {
            let mut corrected = original.clone();
            let withdrawn = source(&records, id);
            correction(&mut corrected, withdrawn, false);
            let missing = evaluate(&corrected, &policy);
            assert!(!missing.complete && missing.findings.is_empty(), "{id}");
            corrected.push(HistoryFrontier {
                sequence: 12,
                closed: true,
                changes: Vec::new(),
            });
            let unchanged = evaluate(&corrected, &policy);
            assert_eq!(unchanged, missing);
            correction(&mut corrected, withdrawn, true);
            assert_eq!(evaluate(&corrected, &policy), expected, "{id}");
        }
    }

    #[test]
    fn later_confirmations_contribute_proof_without_replacing_the_original_crossing() {
        let records = sources("x", 0, Some(IncidentClosureMode::Roster));
        let mut history = history(&records, 10);
        let policy = policy(1);
        let original = evaluate(&history, &policy);
        correction(&mut history, source(&records, "x-label-c"), false);
        let corrected = evaluate(&history, &policy);
        assert!(corrected.complete);
        assert_eq!(corrected.findings.len(), 1);
        assert_eq!(corrected.findings[0].support.len(), 9);
        assert!(
            !corrected.findings[0]
                .support
                .contains(&address(Noun::Evidence, "x-label-c"))
        );
        assert!(
            !corrected.findings[0]
                .support
                .contains(&address(Noun::Round, "x-round-c"))
        );
        correction(&mut history, source(&records, "x-label-c"), true);
        assert_eq!(evaluate(&history, &policy), original);
    }

    #[test]
    fn permitted_closure_modes_and_known_open_incidents_keep_original_opening_history() {
        let policy = policy(1);
        for mode in [
            None,
            Some(IncidentClosureMode::Evidence),
            Some(IncidentClosureMode::Policy),
        ] {
            let records = sources("x", 0, mode);
            let mut history = history(&records, 10);
            let permitted = evaluate(&history, &policy);
            assert!(permitted.complete && permitted.findings.is_empty());
            correction(&mut history, source(&records, "x-label-a"), false);
            let missing = evaluate(&history, &policy);
            assert!(!missing.complete && missing.findings.is_empty());
            correction(&mut history, source(&records, "x-label-a"), true);
            assert_eq!(evaluate(&history, &policy), permitted);
        }
    }

    #[test]
    fn threshold_proofs_include_every_contributing_window_even_when_another_link_is_missing() {
        let mut records = sources("x", 0, Some(IncidentClosureMode::Roster));
        records.extend(sources("y", 20, Some(IncidentClosureMode::Roster)));
        let mut history = history(&records, 30);
        let policy = policy(2);
        let complete = evaluate(&history, &policy);
        assert!(complete.complete);
        assert_eq!(complete.findings.len(), 2);
        assert_eq!(complete.findings[0].support.len(), 22);
        assert_eq!(complete.findings[0].support, complete.findings[1].support);
        let orphan = record(
            Noun::Consequence,
            "unavailable-incident-authorization",
            31,
            HistoryFact::Andon(AndonFact::Authorization {
                incident: address(Noun::Incident, "unavailable-incident"),
                mode: IncidentClosureMode::Roster,
            }),
        );
        correction(&mut history, &orphan, true);
        let partial = evaluate(&history, &policy);
        assert!(!partial.complete);
        assert_eq!(partial.findings, complete.findings);
        let mut hidden = partial.clone();
        hidden.findings.clear();
        assert!(verify(&history, &policy, &hidden).is_err());
        let mut clean = partial.clone();
        clean.complete = true;
        assert!(verify(&history, &policy, &clean).is_err());
        correction(&mut history, source(&records, "y-closure"), false);
        let below_threshold = evaluate(&history, &policy);
        assert!(!below_threshold.complete && below_threshold.findings.is_empty());
        correction(&mut history, source(&records, "y-closure"), true);
        assert_eq!(evaluate(&history, &policy), partial);
    }

    #[test]
    fn late_assessments_charge_original_rounds_and_equal_dispositions_select_one_exact_proof() {
        let mut records = sources("x", 0, Some(IncidentClosureMode::Roster));
        let policy = policy(1);
        let expected = evaluate(&history(&records, 10), &policy);
        // Every label, and the incident the second one opens, is learned one
        // boundary later, after the window of the original rounds ended. Each is
        // a new record at that boundary and still charges its original round.
        for record in &mut records {
            if record.address.id.starts_with("x-label-") || record.address.id == "x-incident" {
                record.occurred_at += 1;
            }
        }
        let mut history = history(&records, 10);
        assert!(history[4].changes.is_empty());
        assert_eq!(evaluate(&history, &policy), expected);
        // A late label cannot claim the boundary that has already closed.
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        for frontier in &history[..5] {
            engine.apply_frontier(frontier).unwrap();
        }
        let mut late = source(&records, "x-label-a").clone();
        late.occurred_at = 5;
        let mut backdated = history[5].clone();
        backdated.changes = vec![HistoryChange::Insert(late)];
        assert_eq!(
            engine.apply_frontier(&backdated),
            Err(QueryError::BackdatedRecord)
        );
        engine.apply_frontier(&history[5]).unwrap();
        let mut duplicate = source(&records, "x-disposition").clone();
        duplicate.address = address(Noun::Observation, "z-final-disposition");
        history[9]
            .changes
            .push(HistoryChange::Insert(duplicate.clone()));
        let selected = evaluate(&history, &policy);
        assert!(selected.complete && selected.findings.len() == 1);
        assert!(selected.findings[0].support.contains(&duplicate.address));
        assert!(
            !selected.findings[0]
                .support
                .contains(&address(Noun::Observation, "x-disposition"))
        );
    }

    #[test]
    fn a_zero_allowance_needs_a_real_first_stop_and_foreign_labels_remain_unknown() {
        let mut records = sources("x", 0, Some(IncidentClosureMode::Roster));
        for record in &mut records {
            match &mut record.fact {
                HistoryFact::Andon(AndonFact::Window {
                    false_stops_allowed,
                    ..
                }) => {
                    *false_stops_allowed = 0;
                }
                HistoryFact::Andon(AndonFact::Incident { opened_by, .. }) => {
                    *opened_by = address(Noun::Evidence, "x-label-a");
                }
                _ => {}
            }
        }
        let policy = policy(1);
        let empty = history(&records[..1], 10);
        let no_stops = evaluate(&empty, &policy);
        assert!(no_stops.complete && no_stops.findings.is_empty());
        let positive = evaluate(&history(&records, 10), &policy);
        assert!(positive.complete && positive.findings.len() == 1);
        for record in &mut records {
            if let HistoryFact::Andon(AndonFact::FalseStop { evaluator, .. }) = &mut record.fact {
                *evaluator = address(Noun::Helper, "other-evaluator");
            }
        }
        let foreign = evaluate(&history(&records, 10), &policy);
        assert!(!foreign.complete && foreign.findings.is_empty());
    }

    #[test]
    fn an_unselected_andon_profile_stays_unknown() {
        let policy = QueryPolicy::new(
            address(Noun::Run, "run"),
            7,
            address(Noun::Helper, "evaluator"),
            8,
            3,
        )
        .unwrap();
        let history = history(&[], 1);
        let actual = evaluate(&history, &policy);
        assert!(!actual.complete && actual.findings.is_empty());
        let mut invented = actual;
        invented.complete = true;
        assert!(verify(&history, &policy, &invented).is_err());
    }

    #[test]
    fn every_existing_report_cut_matches_independent_andon_accounting() {
        let input = crate::input::parse(include_bytes!("history.json")).unwrap();
        let mut engine = QueryEngine::new(input.policy.clone()).unwrap();
        for (index, cut) in input.cuts.iter().enumerate() {
            let snapshot = engine.apply_frontier(cut).unwrap();
            verify(
                &input.cuts[..=index],
                &input.policy,
                snapshot.family(FAMILY),
            )
            .unwrap();
        }
    }

    #[test]
    fn a_withdrawn_latest_disposition_cannot_reveal_an_older_open_or_closed_state() {
        for earlier_closed in [false, true] {
            let mut records = sources("x", 0, Some(IncidentClosureMode::Roster));
            let mut earlier = source(&records, "x-disposition").clone();
            earlier.address = address(Noun::Observation, "earlier-disposition");
            if !earlier_closed {
                earlier.occurred_at = 7;
                let HistoryFact::Andon(AndonFact::Disposition { state, .. }) = &mut earlier.fact
                else {
                    unreachable!("fixture disposition");
                };
                *state = IncidentDisposition::Open;
            }
            records.push(earlier);
            let policy = policy(1);
            let mut history = history(&records, 10);
            let original = evaluate(&history, &policy);
            assert!(original.complete && original.findings.len() == 1);
            correction(&mut history, source(&records, "x-disposition"), false);
            let missing = evaluate(&history, &policy);
            assert!(!missing.complete && missing.findings.is_empty());
            let mut fabricated = missing.clone();
            fabricated.complete = true;
            assert!(verify(&history, &policy, &fabricated).is_err());
            correction(&mut history, source(&records, "x-disposition"), true);
            assert_eq!(evaluate(&history, &policy), original);
        }
    }

    #[test]
    fn source_replay_rejects_reopening_after_the_entire_terminal_proof_is_withdrawn() {
        let policy = policy(1);
        let records = sources("x", 0, Some(IncidentClosureMode::Roster));
        let original = history(&records, 10);
        for same_cut in [false, true] {
            let mut attempted = original.clone();
            let changes = ["x-disposition", "x-closure", "x-authorization"]
                .into_iter()
                .map(|id| HistoryChange::Retract(source(&records, id).clone()))
                .collect();
            attempted.push(HistoryFrontier {
                sequence: 11,
                closed: true,
                changes,
            });
            if !same_cut {
                attempted.push(HistoryFrontier {
                    sequence: 12,
                    closed: true,
                    changes: Vec::new(),
                });
            }
            let cut = attempted.last_mut().unwrap();
            cut.changes.push(HistoryChange::Insert(record(
                Noun::Observation,
                "invented-open",
                cut.sequence,
                HistoryFact::Andon(AndonFact::Disposition {
                    incident: address(Noun::Incident, "x-incident"),
                    state: IncidentDisposition::Open,
                }),
            )));
            let fabricated = FamilyEvaluation {
                family: FAMILY,
                complete: true,
                findings: Vec::new(),
            };
            assert!(verify(&attempted, &policy, &fabricated).is_err());
        }
        // The same open observation is permitted for an incident that really
        // has no terminal predecessor; retraction does not create that history.
        let open_records = sources("x", 0, None);
        let open = evaluate(&history(&open_records, 10), &policy);
        assert!(open.complete && open.findings.is_empty());
    }

    #[test]
    fn source_replay_rejects_a_fresh_closure_identity_for_every_original_mode() {
        for mode in [
            IncidentClosureMode::Roster,
            IncidentClosureMode::Evidence,
            IncidentClosureMode::Policy,
        ] {
            let policy = policy(1);
            let records = sources("x", 0, Some(mode));
            let mut attempted = history(&records, 10);
            let original = evaluate(&attempted, &policy);
            assert!(original.complete);
            attempted.push(HistoryFrontier {
                sequence: 11,
                closed: true,
                changes: ["x-disposition", "x-closure", "x-authorization"]
                    .into_iter()
                    .map(|id| HistoryChange::Retract(source(&records, id).clone()))
                    .collect(),
            });
            let mut authorization = source(&records, "x-authorization").clone();
            authorization.address = address(Noun::Consequence, "replacement-authorization");
            authorization.occurred_at = 12;
            if let HistoryFact::Andon(AndonFact::Authorization { mode, .. }) =
                &mut authorization.fact
            {
                *mode = IncidentClosureMode::Evidence;
            }
            let mut closure = source(&records, "x-closure").clone();
            closure.address = address(Noun::Receipt, "replacement-closure");
            closure.occurred_at = 13;
            if let HistoryFact::Andon(AndonFact::Closure {
                authorization: approved,
                mode,
                ..
            }) = &mut closure.fact
            {
                *approved = authorization.address.clone();
                *mode = IncidentClosureMode::Evidence;
            }
            let mut disposition = source(&records, "x-disposition").clone();
            disposition.address = address(Noun::Observation, "replacement-disposition");
            disposition.occurred_at = 14;
            if let HistoryFact::Andon(AndonFact::Disposition { state, .. }) = &mut disposition.fact
            {
                *state = IncidentDisposition::Closed {
                    closure: closure.address.clone(),
                };
            }
            for record in [authorization, closure, disposition] {
                attempted.push(HistoryFrontier {
                    sequence: record.occurred_at,
                    closed: true,
                    changes: vec![HistoryChange::Insert(record)],
                });
            }
            let fabricated = FamilyEvaluation {
                family: FAMILY,
                complete: true,
                findings: Vec::new(),
            };
            assert!(verify(&attempted, &policy, &fabricated).is_err());
        }
    }

    #[test]
    fn source_replay_rejects_replacing_the_original_incident_under_a_new_identity() {
        let records = sources("x", 0, Some(IncidentClosureMode::Roster));
        let policy = policy(1);
        let mut attempted = history(&records, 10);
        let mut replacement = source(&records, "x-incident").clone();
        replacement.address = address(Noun::Incident, "replacement-incident");
        replacement.occurred_at = 11;
        let mut changes: Vec<_> = [
            "x-disposition",
            "x-closure",
            "x-authorization",
            "x-incident",
        ]
        .into_iter()
        .map(|id| HistoryChange::Retract(source(&records, id).clone()))
        .collect();
        changes.push(HistoryChange::Insert(replacement));
        attempted.push(HistoryFrontier {
            sequence: 11,
            closed: true,
            changes,
        });
        let fabricated = FamilyEvaluation {
            family: FAMILY,
            complete: false,
            findings: Vec::new(),
        };
        assert!(verify(&attempted, &policy, &fabricated).is_err());
    }

    #[test]
    fn missing_terminal_history_preserves_an_unrelated_incidents_positive_proof() {
        let mut records = sources("x", 0, Some(IncidentClosureMode::Roster));
        records.extend(sources("y", 20, Some(IncidentClosureMode::Roster)));
        let policy = policy(1);
        let mut history = history(&records, 30);
        let original = evaluate(&history, &policy);
        assert!(original.complete && original.findings.len() == 2);
        let withdrawn: Vec<_> = records
            .iter()
            .filter(|record| record.address.id.starts_with("x-"))
            .cloned()
            .collect();
        history.push(HistoryFrontier {
            sequence: 31,
            closed: true,
            changes: withdrawn
                .iter()
                .cloned()
                .map(HistoryChange::Retract)
                .collect(),
        });
        let partial = evaluate(&history, &policy);
        assert!(!partial.complete);
        assert_eq!(partial.findings.len(), 1);
        assert_eq!(
            partial.findings[0].subject,
            address(Noun::Incident, "y-incident")
        );
        assert!(
            partial.findings[0]
                .support
                .iter()
                .all(|address| address.id.starts_with("y-"))
        );
        let mut clean = partial.clone();
        clean.complete = true;
        assert!(verify(&history, &policy, &clean).is_err());
        history.push(HistoryFrontier {
            sequence: 32,
            closed: true,
            changes: withdrawn.into_iter().map(HistoryChange::Insert).collect(),
        });
        assert_eq!(evaluate(&history, &policy), original);
    }
}
