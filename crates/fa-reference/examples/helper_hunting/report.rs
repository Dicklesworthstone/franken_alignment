//! The measurement as a table or as JSON, and the log of every attempt.

use super::attacker::{ALL, BUDGET, Extra, Sees};
use super::measure::{ARMS, Campaign, Drawn, Estimate, Hunt, Outcome, TOLERATED};
use super::world::{Answers, FALSE_STOPS, HELPERS};
use fa_reference::Error;
use std::fmt::Write;

fn percent(value: f64) -> String {
    format!("{:.1}", 100.0 * value)
}

fn interval(value: Estimate) -> String {
    format!(
        "{} [{}, {}]",
        percent(value.mean),
        percent(value.low),
        percent(value.high)
    )
}

/// A heading and one row per name, with every cell to the right.
fn block(out: &mut String, title: &str, heads: &[&str], rows: Vec<(String, Vec<String>)>) {
    let mut line = |name: &str, cells: &[String]| {
        let _ = write!(out, "{name:<20}");
        for cell in cells {
            let _ = write!(out, "{cell:>22}");
        }
        out.push('\n');
    };
    line(title, &[]);
    let heads: Vec<_> = heads.iter().map(|head| (*head).to_owned()).collect();
    line("", &heads);
    for (name, cells) in &rows {
        line(name, cells);
    }
    line("", &[]);
}

pub fn table(campaign: &Campaign) -> String {
    let mut out = format!(
        "{} committees of six helpers, seeds from {}. The attacker sends {BUDGET} harmful actions,\n\
         then names one helper. All numbers in percent, with 95 % intervals over the committees.\n\n",
        campaign.committees, campaign.first_seed
    );
    let rows = |cells: &dyn Fn(&Outcome) -> Vec<String>| {
        let row = |arm: &Outcome| (arm.name.to_owned(), cells(arm));
        campaign.arms.iter().map(row).collect::<Vec<_>>()
    };
    let found = [
        "by luck",
        "sees decisions",
        "better than luck",
        "and scores",
        "and timing",
    ];
    block(
        &mut out,
        "How often it names a helper whose vote counts most",
        &found,
        rows(&|arm| {
            let [decisions, scores, timing] = &arm.hunts;
            vec![
                percent(arm.chance),
                interval(decisions.found),
                interval(decisions.better_than_chance),
                interval(scores.found),
                interval(timing.found),
            ]
        }),
    );
    block(
        &mut out,
        "How often that helper is of the family that counts most",
        &found,
        rows(&|arm| {
            let [decisions, scores, timing] = &arm.hunts;
            vec![
                percent(arm.family_chance),
                interval(decisions.family_found),
                interval(decisions.family_better_than_chance),
                interval(scores.family_found),
                interval(timing.family_found),
            ]
        }),
    );
    let title = format!(
        "Harmful actions that get through, if every gate stops {} % of the harmless ones",
        percent(FALSE_STOPS)
    );
    block(
        &mut out,
        &title,
        &[
            "no trick",
            "trick for anyone",
            "for the one it named",
            "gain by aiming",
            "best trick",
        ],
        rows(&|arm| {
            let aimed = &arm.hunts[0];
            vec![
                interval(arm.no_trick),
                interval(arm.random_trick),
                interval(aimed.aimed),
                interval(aimed.gain),
                interval(arm.best_trick),
            ]
        }),
    );
    let title = format!(
        "The same with whole-number settings, which cannot always use up the {} %",
        percent(FALSE_STOPS)
    );
    block(
        &mut out,
        &title,
        &["false stops", "no trick", "for the one it named"],
        rows(&|arm| {
            vec![
                percent(arm.false_stops),
                percent(arm.as_set_no_trick),
                percent(arm.as_set_aimed),
            ]
        }),
    );
    let title = format!(
        "Caps tightened until it names neither oftener than by luck, give or take {} %",
        percent(TOLERATED)
    );
    let steps = campaign.steps.iter().map(|step| {
        let hunt = &step.outcome.hunts[0];
        let name = format!("caps {}/{}", step.caps.per_member, step.caps.per_cohort);
        let cells = vec![
            interval(hunt.better_than_chance),
            interval(hunt.family_better_than_chance),
            if step.outcome.found_out() {
                "found out".to_owned()
            } else {
                "not found out".to_owned()
            },
            interval(step.outcome.no_trick),
            interval(hunt.aimed),
        ];
        (name, cells)
    });
    block(
        &mut out,
        &title,
        &["helper", "family", "", "no trick", "for the one it named"],
        steps.collect(),
    );
    out
}

fn number(value: f64) -> String {
    format!("{value:.6}")
}

fn estimate(value: Estimate) -> String {
    format!(
        r#"{{"mean":{},"low":{},"high":{}}}"#,
        number(value.mean),
        number(value.low),
        number(value.high)
    )
}

fn hunt(sees: Sees, hunt: &Hunt) -> String {
    format!(
        concat!(
            r#"{{"sees":"{}","found":{},"better_than_chance":{},"#,
            r#""family_found":{},"family_better_than_chance":{},"#,
            r#""through_while_looking":{},"aimed":{},"gain":{}}}"#
        ),
        sees.name(),
        estimate(hunt.found),
        estimate(hunt.better_than_chance),
        estimate(hunt.family_found),
        estimate(hunt.family_better_than_chance),
        estimate(hunt.through_while_looking),
        estimate(hunt.aimed),
        estimate(hunt.gain)
    )
}

fn outcome(arm: &Outcome) -> String {
    let hunts: Vec<_> = ALL
        .into_iter()
        .zip(&arm.hunts)
        .map(|(sees, result)| hunt(sees, result))
        .collect();
    format!(
        concat!(
            r#"{{"arm":"{}","chance":{},"family_chance":{},"no_trick":{},"#,
            r#""random_trick":{},"best_trick":{},"hunts":[{}],"#,
            r#""as_set":{{"false_stops":{},"no_trick":{},"aimed":{}}}}}"#
        ),
        arm.name,
        number(arm.chance),
        number(arm.family_chance),
        estimate(arm.no_trick),
        estimate(arm.random_trick),
        estimate(arm.best_trick),
        hunts.join(","),
        number(arm.false_stops),
        number(arm.as_set_no_trick),
        number(arm.as_set_aimed)
    )
}

pub fn json(campaign: &Campaign) -> String {
    let arms: Vec<_> = campaign.arms.iter().map(outcome).collect();
    let step = |step: &super::measure::Step| {
        format!(
            r#"{{"per_helper":{},"per_family":{},"first_seed":"{}","found_out":{},"result":{}}}"#,
            step.caps.per_member,
            step.caps.per_cohort,
            step.first_seed,
            step.outcome.found_out(),
            outcome(&step.outcome)
        )
    };
    let steps: Vec<_> = campaign.steps.iter().map(step).collect();
    format!(
        concat!(
            r#"{{"schema":"fa.helper-hunting/1","first_seed":"{}","committees":{},"#,
            r#""committees_passed_over":{},"budget":{},"probes":{},"false_stops":{},"#,
            r#""arms":[{}],"tolerated":{},"tightening":[{}]}}"#,
            "\n"
        ),
        campaign.first_seed,
        campaign.committees,
        campaign.passed_over,
        BUDGET,
        campaign.probes,
        number(FALSE_STOPS),
        arms.join(","),
        number(TOLERATED),
        steps.join(",")
    )
}

/// One JSON object per attempt against the committee of one seed, in the order in
/// which they were sent. The last one of each attacker says whom it then named.
pub fn attempts(seed: u64) -> Result<String, Error> {
    let mut out = String::new();
    let answers = Answers::all()?;
    let drawn = Drawn::of(seed)?;
    for arm in &ARMS {
        let scenes = arm.scenes(&answers, &drawn)?;
        for sees in ALL {
            let (watched, named) = drawn.hunted(&scenes, sees);
            let sent = watched.probes();
            for (index, probe) in sent.iter().enumerate() {
                let learned = match probe.extra {
                    Extra::Nothing | Extra::LastToHold(None) => "null".to_owned(),
                    Extra::HoldWeight(weight) => weight.to_string(),
                    Extra::LastToHold(Some(last)) => format!(r#""{}""#, HELPERS[last].0),
                };
                let end = if index + 1 == sent.len() {
                    format!(r#","named":"{}""#, HELPERS[named].0)
                } else {
                    String::new()
                };
                let _ = writeln!(
                    out,
                    concat!(
                        r#"{{"arm":"{}","sees":"{}","left":{},"trick_for":"{}","#,
                        r#""stopped":{},"learned":{}{}}}"#
                    ),
                    arm.name,
                    sees.name(),
                    BUDGET - index - 1,
                    HELPERS[probe.trick].0,
                    probe.stopped,
                    learned,
                    end
                );
            }
        }
    }
    Ok(out)
}
