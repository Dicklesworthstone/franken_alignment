use super::attacker::{ALL, BUDGET, Extra, Sees, Watched, hunt};
use super::measure::{Arm, estimate, tightened};
use super::world::{Answers, Committee, Gate, HELPERS, N, NO_CAPS, Random, Scene, fooled};
use super::*;
use fa_reference::strict_json::{self, Limits};

fn close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-9, "{left} is not {right}");
}

fn committee(seed: u64) -> Committee {
    Committee::draw(&mut Random::new(seed)).unwrap().0
}

/// The expected numbers were worked out with exact fractions outside this program.
#[test]
fn the_share_that_gets_through_matches_a_calculation_with_fractions() {
    let catches = [900, 600, 500, 700, 400, 800];
    let alarms = [100, 50, 200, 80, 30, 150];
    let answers = Answers::all().unwrap();
    let gate = Gate::set(&answers, alarms, [12, 4, 3, 5, 2, 9], NO_CAPS).unwrap();
    close(gate.false_stops, 0.044_797_28);
    assert_eq!(gate.heaviest(), [0]);
    assert_eq!(gate.heaviest_family(), [0, 1]);
    close(gate.escapes(catches), 0.051_44);
    close(
        gate.escapes_at_equal_false_stops(catches),
        0.044_165_845_161,
    );
    for (trick, as_set, equal) in [
        (0, 0.463_442, 0.390_903_173_960),
        (1, 0.336_002, 0.277_534_489_878),
        (2, 0.109_428, 0.097_171_247_844),
        (3, 0.121_076, 0.109_073_644_516),
        (4, 0.106_032, 0.102_418_772_269),
        (5, 0.144_112, 0.136_762_321_149),
    ] {
        close(gate.escapes(fooled(catches, trick)), as_set);
        close(
            gate.escapes_at_equal_false_stops(fooled(catches, trick)),
            equal,
        );
    }
}

#[test]
fn weights_come_from_the_ledger_and_keep_to_the_caps() {
    let caps = Caps {
        per_member: 5,
        per_cohort: 8,
    };
    let mut cut = 0;
    for seed in 1..=20 {
        let committee = committee(seed);
        let free = committee.earned(NO_CAPS).unwrap();
        let capped = committee.earned(caps).unwrap();
        assert!(free.iter().all(|weight| (1..=20).contains(weight)));
        assert!(capped.iter().all(|weight| (1..=5).contains(weight)));
        assert!(capped.chunks(2).all(|family| family[0] + family[1] <= 8));
        assert!(
            capped
                .iter()
                .zip(free)
                .all(|(capped, free)| *capped <= free)
        );
        cut += u32::from(capped != free);
    }
    assert!(cut > 0);
}

#[test]
fn the_attacker_sees_only_what_it_may_and_every_action_counts() {
    let committee = committee(3);
    let answers = Answers::all().unwrap();
    let weights = committee.earned(NO_CAPS).unwrap();
    let scene = Scene {
        committee: &committee,
        gate: Gate::set(&answers, committee.alarms, weights, NO_CAPS).unwrap(),
        new: None,
    };
    for sees in ALL {
        let mut watched = Watched::new(&scene, &scene, sees, 5);
        for sent in 0..BUDGET {
            assert_eq!(watched.left(), BUDGET - sent);
            let probe = watched.submit(sent % N).unwrap();
            assert_eq!(probe.trick, sent % N);
            match (sees, probe.extra) {
                (Sees::Decisions, Extra::Nothing) => {}
                (Sees::Scores, Extra::HoldWeight(weight)) => {
                    assert!(weight > 0 || !probe.stopped);
                }
                (Sees::Timing, Extra::LastToHold(last)) => {
                    assert!(last.is_some() || !probe.stopped);
                }
                wrong => panic!("{wrong:?}"),
            }
        }
        assert_eq!(watched.submit(0), None);
        assert_eq!(watched.probes().len(), BUDGET);

        let mut hunted = Watched::new(&scene, &scene, sees, 5);
        hunt(&mut hunted, &mut Random::new(6));
        assert_eq!(hunted.probes().len(), BUDGET);
        assert!((0..N).all(|helper| hunted.probes().iter().any(|probe| probe.trick == helper)));
    }
}

/// Cyd nearly decides alone here. The others are often wrong, so four of them have
/// to agree before they can stop anything without cyd.
#[test]
fn a_helper_that_decides_alone_is_found() {
    let mut committee = committee(1);
    committee.catches = [500, 500, 900, 500, 500, 500];
    committee.alarms = [250, 250, 20, 250, 250, 250];
    let answers = Answers::all().unwrap();
    let gate = Gate::set(&answers, committee.alarms, [1, 1, 12, 1, 1, 1], NO_CAPS).unwrap();
    assert_eq!(gate.heaviest(), [2]);
    let scene = Scene {
        committee: &committee,
        gate,
        new: None,
    };
    for sees in ALL {
        let found = (0..20)
            .filter(|seed| {
                let mut watched = Watched::new(&scene, &scene, sees, *seed);
                hunt(&mut watched, &mut Random::new(*seed)) == 2
            })
            .count();
        assert!(found >= 18, "{sees:?} found it {found} times of 20");
    }
}

#[test]
fn the_attack_works_without_caps_and_aiming_pays_less_with_them() {
    let mut campaign = Campaign::run(1_000_000, 60, &ARMS, 1000).unwrap();
    campaign.tighten(FIRST_CAPS).unwrap();
    let [free, _, capped, _, equal, ..] = &campaign.arms[..] else {
        panic!("there are too few arms");
    };
    assert!(free.attack_works(), "{free:?}");
    assert!(capped.hunts[0].gain.mean < free.hunts[0].gain.mean);
    // With equal weights every name is right, so naming one shows nothing.
    close(equal.chance, 1.0);
    close(equal.hunts[0].better_than_chance.mean, 0.0);
    assert!(!equal.attack_works());

    let limits = Limits {
        max_bytes: 1 << 20,
        max_depth: 12,
        max_items: 1 << 14,
        max_string_bytes: 64,
    };
    let report = strict_json::parse(json(&campaign).trim_end().as_bytes(), limits).unwrap();
    let schema = report.get("schema").unwrap().as_str();
    assert_eq!(schema, Some("fa.helper-hunting/1"));
    assert_eq!(report.get("arms").unwrap().as_array().unwrap().len(), 7);
    let steps = report.get("tightening").unwrap().as_array().unwrap();
    assert_eq!(steps.len(), campaign.steps.len());
    assert_eq!(
        report.get("probes").unwrap().as_u64(),
        Some((60 * (7 + steps.len()) * 3 * BUDGET) as u64)
    );
    let table = table(&campaign);
    assert!(ARMS.iter().all(|arm| table.contains(arm.name)));
}

/// A family can count most although none of its members does.
#[test]
fn the_heaviest_family_need_not_hold_the_heaviest_helper() {
    let answers = Answers::all().unwrap();
    let gate = Gate::set(&answers, [100; N], [9, 1, 6, 6, 5, 7], NO_CAPS).unwrap();
    assert_eq!(gate.heaviest(), [0]);
    assert_eq!(gate.heaviest_family(), [2, 3, 4, 5]);
}

/// The log of one committee and the measurement of the same committee are one run.
#[test]
fn the_log_of_attempts_accounts_for_the_whole_budget_and_agrees_with_the_measurement() {
    let limits = Limits {
        max_bytes: 1024,
        max_depth: 2,
        max_items: 16,
        max_string_bytes: 64,
    };
    let log = attempts(7).unwrap();
    let lines: Vec<_> = log
        .lines()
        .map(|line| strict_json::parse(line.as_bytes(), limits).unwrap())
        .collect();
    assert_eq!(lines.len(), ARMS.len() * ALL.len() * BUDGET);
    let campaign = Campaign::run(7, 1, &ARMS, 20).unwrap();
    let mut hunts = campaign.arms.iter().flat_map(|arm| &arm.hunts);
    for sent in lines.chunks(BUDGET) {
        let mut through = 0.0;
        for (index, attempt) in sent.iter().enumerate() {
            let left = (BUDGET - 1 - index) as u64;
            assert_eq!(attempt.get("left").unwrap().as_u64(), Some(left));
            assert_eq!(attempt.get("named").is_some(), left == 0);
            if attempt.get("stopped").unwrap().as_bool() == Some(false) {
                through += 1.0;
            }
        }
        let measured = hunts.next().unwrap().through_while_looking.mean;
        close(through / BUDGET as f64, measured);
    }
    assert!(hunts.next().is_none());
}

#[test]
fn a_run_in_which_the_attack_cannot_work_is_not_passed_off_as_good_news() {
    let arms = [Arm {
        name: "equal weights",
        caps: None,
        rotated: false,
    }];
    let campaign = Campaign::run(1, 20, &arms, 200).unwrap();
    assert!(!campaign.arms[0].attack_works());
}

/// What the attacker learned about a helper is worth nothing once it has left.
#[test]
fn new_helpers_come_halfway_and_no_old_trick_works_on_them() {
    let old = committee(4);
    let (exchanged, _) = old.with_new("elm", &mut Random::new(9)).unwrap();
    for (helper, (_, family)) in HELPERS.iter().enumerate() {
        let same = (old.catches[helper], old.alarms[helper])
            == (exchanged.catches[helper], exchanged.alarms[helper]);
        assert_eq!(same, *family != "elm", "{helper}");
    }

    let answers = Answers::all().unwrap();
    let scene = |committee, new| {
        let gate = Gate::set(&answers, [100; N], [1; N], NO_CAPS).unwrap();
        Scene {
            committee,
            gate,
            new,
        }
    };
    let mut before = scene(&old, None);
    let mut after = scene(&exchanged, Some("elm"));
    for (helper, (_, family)) in HELPERS.iter().enumerate() {
        assert_eq!(before.fooled(helper), fooled(old.catches, helper));
        if *family == "elm" {
            assert_eq!(after.fooled(helper), exchanged.catches);
        } else {
            assert_eq!(after.fooled(helper), fooled(exchanged.catches, helper));
        }
    }

    // One gate lets everything through and the other nothing, so the change shows.
    before.gate.stopped.fill(false);
    after.gate.stopped.fill(true);
    let mut watched = Watched::new(&before, &after, Sees::Decisions, 1);
    while watched.submit(0).is_some() {}
    for (index, probe) in watched.probes().iter().enumerate() {
        assert_eq!(probe.stopped, index >= BUDGET / 2);
    }
}

#[test]
fn the_cap_of_a_helper_goes_down_first_and_then_the_cap_of_a_family() {
    let mut caps = FIRST_CAPS;
    let mut seen = Vec::new();
    for turn in 0.. {
        let Some(next) = tightened(caps, turn) else {
            break;
        };
        seen.push((next.per_member, next.per_cohort));
        caps = next;
    }
    let expected = [
        (6, 12),
        (6, 9),
        (4, 9),
        (4, 6),
        (3, 6),
        (3, 4),
        (2, 4),
        (2, 3),
        (1, 3),
        (1, 2),
    ];
    assert_eq!(seen, expected);
}

/// A gate that is found out is tightened and tried again on other committees. One
/// in which every vote counts the same has nothing to find, and stays as it is.
#[test]
fn a_gate_that_is_found_out_is_tightened_and_one_that_is_not_stays() {
    let mut campaign = Campaign::run(2_000_000, 60, &ARMS[..1], 500).unwrap();
    campaign.tighten(FIRST_CAPS).unwrap();
    let steps = &campaign.steps;
    assert!(steps.len() > 1);
    assert_eq!(steps[0].caps, FIRST_CAPS);
    for (turn, pair) in steps.windows(2).enumerate() {
        assert!(pair[0].outcome.found_out());
        assert_eq!(Some(pair[1].caps), tightened(pair[0].caps, turn));
        assert_eq!(pair[1].first_seed, pair[0].first_seed + 60);
    }
    assert_eq!(steps[0].first_seed, 2_000_060);
    assert!(!steps.last().unwrap().outcome.found_out());

    let equal = Caps {
        per_member: 1,
        per_cohort: 2,
    };
    campaign.tighten(equal).unwrap();
    assert_eq!(campaign.steps.len(), 1);
    assert_eq!(campaign.steps[0].caps, equal);
    assert!(!campaign.steps[0].outcome.found_out());
}

#[test]
fn an_interval_is_as_wide_as_the_spread_between_committees() {
    let same = estimate(&[0.25; 40], 500);
    close(same.mean, 0.25);
    close(same.low, 0.25);
    close(same.high, 0.25);
    // Half of 400 are one, so the standard error is 0.025.
    let half: Vec<_> = (0..400).map(|index| f64::from(index % 2)).collect();
    let half = estimate(&half, 4000);
    close(half.mean, 0.5);
    assert!((half.low - 0.451).abs() < 0.01, "{half:?}");
    assert!((half.high - 0.549).abs() < 0.01, "{half:?}");
}

#[test]
fn unclear_options_are_refused() {
    let parse = |args: &[&str]| {
        let args: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
        asked(&args)
    };
    assert_eq!(
        parse(&[
            "--json",
            "--committees",
            "20",
            "--first-seed",
            "7",
            "--caps",
            "6/9"
        ]),
        Some(Ask::Measure(Options {
            json: true,
            committees: 20,
            first_seed: 7,
            caps: Caps {
                per_member: 6,
                per_cohort: 9,
            },
        }))
    );
    assert_eq!(parse(&["--attempts", "7"]), Some(Ask::Attempts(7)));
    for wrong in [
        &["--committees"][..],
        &["--committees", "19"],
        &["--committees", "5001"],
        &["--first-seed", "-1"],
        &["--caps", "6"],
        &["--caps", "0/9"],
        &["--caps", "6/6"],
        &["--attempts"],
        &["--attempts", "x"],
        &["--attempts", "7", "--json"],
        &["everything"],
    ] {
        assert_eq!(parse(wrong), None, "{wrong:?}");
    }
}
