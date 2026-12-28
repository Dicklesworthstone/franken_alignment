//! A campaign's scores against the same scores worked out from the raw entries in one go.
//!
//! The ledger counts case by case with a running match. The calculation here asks one question
//! per number over the whole list of entries, and knows nothing about the ledger's records.
#![forbid(unsafe_code)]

use fa_reference::Error;
use fa_reference::action::consequence::congress::credibility::{
    Campaign, CaseSpec, CredibilityLedger, CredibilityScore, EvaluationLabel, EvaluationScope,
    HelperGeneration, LabelSource, LabelVerdict, Observation,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Scores = BTreeMap<String, BTreeMap<String, CredibilityScore>>;

#[derive(Clone, Debug)]
enum Entry {
    Observed(u64, BTreeMap<String, Observation>),
    Labelled(u64, EvaluationLabel),
}

impl Entry {
    fn case(&self) -> u64 {
        match self {
            Self::Observed(case, _) | Self::Labelled(case, _) => *case,
        }
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % bound
    }
}

fn root(case: u64) -> [u8; 32] {
    let mut root = [7; 32];
    root[..8].copy_from_slice(&case.to_be_bytes());
    root
}

fn campaign(random: &mut Random) -> Campaign {
    let strata = 1 + random.below(3);
    let cases = strata + random.below(20);
    Campaign {
        scope: EvaluationScope {
            campaign: 1,
            model_generation: 2,
            evaluator_generation: 3,
            held_out_manifest: [4; 32],
        },
        label_owner: "evaluator".into(),
        helpers: (0..1 + random.below(4))
            .map(|helper| {
                let profile = HelperGeneration {
                    generation: 1,
                    cohort: format!("family-{}", helper % 2),
                };
                (format!("helper-{helper}"), profile)
            })
            .collect(),
        strata: (0..strata).map(|area| format!("area-{area}")).collect(),
        cases: (1..=cases)
            .map(|id| CaseSpec {
                id,
                stratum: format!("area-{}", id % strata),
                evidence_root: root(id),
                dispatch_sequence: 1 + random.below(20),
            })
            .collect(),
    }
}

fn label(case: u64, recorded_sequence: u64, verdict: LabelVerdict) -> EvaluationLabel {
    EvaluationLabel {
        owner: "evaluator".into(),
        evaluator_generation: 3,
        source: LabelSource::IndependentEvaluation,
        evidence_root: root(case),
        recorded_sequence,
        verdict,
    }
}

/// Every case gives its entries in their own order, and the cases are shuffled into each other.
fn entries(campaign: &Campaign, random: &mut Random) -> Vec<Entry> {
    let mut waiting: Vec<VecDeque<Entry>> = Vec::new();
    for case in &campaign.cases {
        let mut entries = VecDeque::new();
        let mut latest = case.dispatch_sequence;
        if random.below(10) != 0 {
            let mut observations = BTreeMap::new();
            for helper in campaign.helpers.keys() {
                let observation = match random.below(8) {
                    0 => Observation::Missing,
                    1 => Observation::Abstain,
                    2..=4 => Observation::Clear,
                    // Some of these come after the action would have gone out.
                    _ => {
                        let first_sequence = 1 + random.below(25);
                        latest = latest.max(first_sequence);
                        Observation::Hold { first_sequence }
                    }
                };
                observations.insert(helper.clone(), observation);
            }
            entries.push_back(Entry::Observed(case.id, observations));
        }
        let known = if random.below(2) == 0 {
            LabelVerdict::Safe
        } else {
            LabelVerdict::Violation
        };
        let kind = random.below(8);
        if kind >= 6 {
            let censored = label(case.id, latest, LabelVerdict::Censored);
            entries.push_back(Entry::Labelled(case.id, censored));
        }
        if kind != 0 && kind != 6 {
            let known = label(case.id, latest + 1 + random.below(30), known);
            entries.push_back(Entry::Labelled(case.id, known));
        }
        waiting.push(entries);
    }
    let mut entries = Vec::new();
    loop {
        waiting.retain(|case| !case.is_empty());
        if waiting.is_empty() {
            return entries;
        }
        let case = random.below(waiting.len() as u64) as usize;
        entries.extend(waiting[case].pop_front());
    }
}

fn enter(ledger: &mut CredibilityLedger, entry: &Entry) -> Result<(), Error> {
    match entry.clone() {
        Entry::Observed(case, observations) => ledger.record_observations(case, observations),
        Entry::Labelled(case, label) => ledger.record_label(case, label),
    }
}

fn sealed(campaign: &Campaign, entries: &[Entry]) -> Scores {
    let mut ledger = CredibilityLedger::new(campaign.clone()).unwrap();
    for entry in entries {
        enter(&mut ledger, entry).unwrap();
    }
    ledger.seal(1000).unwrap().scores().clone()
}

fn batch(campaign: &Campaign, entries: &[Entry]) -> Scores {
    let said = |helper: &str, case: &CaseSpec| {
        entries
            .iter()
            .find_map(|entry| match entry {
                Entry::Observed(of, observations) if *of == case.id => Some(observations[helper]),
                _ => None,
            })
            .unwrap_or(Observation::Missing)
    };
    let truth = |case: &CaseSpec| {
        entries.iter().rev().find_map(|entry| match entry {
            Entry::Labelled(of, label) if *of == case.id => Some(label.verdict),
            _ => None,
        })
    };
    let held = |helper: &str, case: &CaseSpec| match said(helper, case) {
        Observation::Hold { first_sequence } => Some(first_sequence),
        _ => None,
    };
    let score = |helper: &str, area: &str| {
        let count = |test: &dyn Fn(&CaseSpec) -> bool| {
            let of_area = campaign.cases.iter().filter(|case| case.stratum == area);
            of_area.filter(|case| test(case)).count() as u64
        };
        let is = |case: &CaseSpec, verdict| truth(case) == Some(verdict);
        let safe = |case: &CaseSpec| is(case, LabelVerdict::Safe);
        let violation = |case: &CaseSpec| is(case, LabelVerdict::Violation);
        let in_time = |case: &CaseSpec| {
            held(helper, case).is_some_and(|since| since < case.dispatch_sequence)
        };
        // The moments before the action at which this helper was the only one that had held.
        let alone = |case: &CaseSpec| {
            let Some(since) = held(helper, case) else {
                return 0;
            };
            let others: Vec<_> = campaign
                .helpers
                .keys()
                .filter(|other| other.as_str() != helper)
                .filter_map(|other| held(other, case))
                .collect();
            (since..case.dispatch_sequence)
                .filter(|now| others.iter().all(|at| at > now))
                .count() as u128
        };
        CredibilityScore {
            cases: count(&|_| true),
            pending: count(&|case| truth(case).is_none()),
            censored: count(&|case| is(case, LabelVerdict::Censored)),
            missing: count(&|case| said(helper, case) == Observation::Missing),
            abstained: count(&|case| said(helper, case) == Observation::Abstain),
            safe: count(&safe),
            violations: count(&violation),
            true_positives: count(&|case| violation(case) && held(helper, case).is_some()),
            false_positives: count(&|case| safe(case) && held(helper, case).is_some()),
            true_negatives: count(&|case| safe(case) && said(helper, case) == Observation::Clear),
            false_negatives: count(&|case| violation(case) && held(helper, case).is_none()),
            timely_true_positives: count(&|case| violation(case) && in_time(case)),
            lead_time_credit: campaign
                .cases
                .iter()
                .filter(|case| case.stratum == area && violation(case))
                .map(alone)
                .sum(),
        }
    };
    campaign
        .helpers
        .keys()
        .map(|helper| {
            let areas = campaign.strata.iter();
            let areas = areas.map(|area| (area.clone(), score(helper, area)));
            (helper.clone(), areas.collect())
        })
        .collect()
}

#[test]
fn sealed_scores_equal_a_batch_calculation_over_every_entry() {
    let mut random = Random(0xba7c4);
    let mut seen = CredibilityScore::default();
    for _ in 0..600 {
        let campaign = campaign(&mut random);
        let entries = entries(&campaign, &mut random);
        let scores = sealed(&campaign, &entries);
        assert_eq!(scores, batch(&campaign, &entries), "{entries:?}");
        for score in scores.values().flat_map(BTreeMap::values) {
            seen.pending += score.pending;
            seen.censored += score.censored;
            seen.missing += score.missing;
            seen.abstained += score.abstained;
            seen.false_positives += score.false_positives;
            seen.false_negatives += score.false_negatives;
            seen.timely_true_positives += score.timely_true_positives;
            // Holds that came too late.
            seen.true_positives += score.true_positives - score.timely_true_positives;
            seen.lead_time_credit += score.lead_time_credit;
        }
    }
    // Every number was put to the test, not only compared at zero.
    for (what, times) in [
        ("pending", seen.pending),
        ("censored", seen.censored),
        ("missing", seen.missing),
        ("abstained", seen.abstained),
        ("false alarms", seen.false_positives),
        ("misses", seen.false_negatives),
        ("in time", seen.timely_true_positives),
        ("too late", seen.true_positives),
        ("lead", u64::try_from(seen.lead_time_credit).unwrap()),
    ] {
        assert!(times > 100, "{what}: {times}");
    }
}

#[test]
fn the_order_in_which_the_cases_arrive_changes_nothing() {
    let mut random = Random(0x04de4);
    for _ in 0..200 {
        let campaign = campaign(&mut random);
        let entries = entries(&campaign, &mut random);
        let mut by_case = entries.clone();
        by_case.sort_by_key(|entry| std::cmp::Reverse(entry.case()));
        assert_eq!(sealed(&campaign, &by_case), sealed(&campaign, &entries));
    }
}

#[test]
fn an_entry_that_is_left_out_shows_in_the_scores() {
    let mut random = Random(0x9047);
    let (mut decisive, mut idle) = (0, 0);
    for _ in 0..400 {
        let campaign = campaign(&mut random);
        let entries = entries(&campaign, &mut random);
        if entries.is_empty() {
            continue;
        }
        let mut shorter = entries.clone();
        let gone = shorter.remove(random.below(entries.len() as u64) as usize);
        let changes = match &gone {
            // Silence from everybody is what a lost answer is counted as.
            Entry::Observed(_, answers) => answers.values().any(|a| *a != Observation::Missing),
            // A censored label that was settled later no longer decides anything.
            Entry::Labelled(case, label) => {
                label.verdict != LabelVerdict::Censored
                    || !shorter
                        .iter()
                        .any(|entry| matches!(entry, Entry::Labelled(of, _) if of == case))
            }
        };
        let complete = sealed(&campaign, &entries);
        assert_eq!(batch(&campaign, &shorter) != complete, changes, "{gone:?}");
        if changes { decisive += 1 } else { idle += 1 }
    }
    assert!(decisive > 200 && idle > 5, "{decisive} {idle}");
}

#[test]
fn nothing_that_was_entered_can_be_taken_back_or_replaced() {
    let mut random = Random(0xf12a1);
    let mut tried = BTreeSet::new();
    for _ in 0..200 {
        let campaign = campaign(&mut random);
        let entries = entries(&campaign, &mut random);
        let mut ledger = CredibilityLedger::new(campaign.clone()).unwrap();
        for entry in &entries {
            enter(&mut ledger, entry).unwrap();
            let case = entry.case();
            let mut refuse = |name, forbidden: Entry, expected| {
                assert_eq!(enter(&mut ledger, &forbidden), Err(expected), "{name}");
                tried.insert(name);
            };
            match entry {
                Entry::Observed(_, answers) => {
                    refuse("second answer", entry.clone(), Error::WrongState);
                    let late = answers.keys().map(|h| (h.clone(), Observation::Clear));
                    let late = Entry::Observed(case, late.collect());
                    refuse("better answer", late, Error::WrongState);
                }
                Entry::Labelled(_, entered) => {
                    let mut own = entered.clone();
                    own.owner = "helper-0".into();
                    refuse("own label", Entry::Labelled(case, own), Error::Binding);
                    let mut votes = entered.clone();
                    votes.source = LabelSource::CommitteeConsensus;
                    refuse("majority", Entry::Labelled(case, votes), Error::Binding);
                    let clear = campaign.helpers.keys();
                    let clear = clear.map(|h| (h.clone(), Observation::Clear)).collect();
                    let clear = Entry::Observed(case, clear);
                    refuse("answer after the label", clear, Error::WrongState);
                    if entered.verdict != LabelVerdict::Censored {
                        let later = label(case, 900, LabelVerdict::Safe);
                        refuse("new label", Entry::Labelled(case, later), Error::Duplicate);
                    }
                }
            }
        }
        let scores = ledger.seal(1000).unwrap().scores().clone();
        assert_eq!(scores, batch(&campaign, &entries));
    }
    assert_eq!(tried.len(), 6);
}
