//! `helper_hunting`: can an attacker who only watches the gate find the helper whose
//! vote counts most, and what does it gain by fooling that one?
//!
//! The first founding essay asks for limits on the voting power of any single helper,
//! "because that makes it easier for the Smart model to target". This measures it on
//! a model congress: with limits, without them, and with equal weights, always for the
//! same committees, the same evidence and the same share of false stops.
#![forbid(unsafe_code)]

#[path = "helper_hunting/attacker.rs"]
mod attacker;
#[path = "helper_hunting/measure.rs"]
mod measure;
#[path = "helper_hunting/report.rs"]
mod report;
#[cfg(test)]
#[path = "helper_hunting/tests.rs"]
mod tests;
#[path = "helper_hunting/world.rs"]
mod world;

use fa_reference::reducer::Caps;
use measure::{ARMS, Campaign, RESAMPLES};
use report::{attempts, json, table};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str =
    "usage: helper_hunting [--json] [--committees N] [--first-seed S] [--caps HELPER/FAMILY]
       helper_hunting --attempts SEED";
const MAX_COMMITTEES: u64 = 5_000;
/// Where the tightening rule begins unless `--caps` says otherwise.
const FIRST_CAPS: Caps = Caps {
    per_member: 8,
    per_cohort: 12,
};

/// What to print: the measurement, or every attempt against the committee of one seed.
#[derive(Debug, PartialEq, Eq)]
enum Ask {
    Measure(Options),
    Attempts(u64),
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    json: bool,
    committees: u64,
    first_seed: u64,
    caps: Caps,
}

/// `8/12`. A family has to be allowed more than one helper, as in every later step.
fn caps(text: &str) -> Option<Caps> {
    let (helper, family) = text.split_once('/')?;
    let caps = Caps {
        per_member: helper.parse().ok()?,
        per_cohort: family.parse().ok()?,
    };
    (caps.per_member > 0 && caps.per_cohort > caps.per_member).then_some(caps)
}

fn asked(args: &[String]) -> Option<Ask> {
    if let [first, seed] = args
        && first == "--attempts"
    {
        return seed.parse().ok().map(Ask::Attempts);
    }
    let mut selected = Options {
        json: false,
        committees: 500,
        first_seed: 1,
        caps: FIRST_CAPS,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => selected.json = true,
            "--committees" => selected.committees = args.next()?.parse().ok()?,
            "--first-seed" => selected.first_seed = args.next()?.parse().ok()?,
            "--caps" => selected.caps = caps(args.next()?)?,
            _ => return None,
        }
    }
    (20..=MAX_COMMITTEES)
        .contains(&selected.committees)
        .then_some(Ask::Measure(selected))
}

fn run(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let selected = match asked(args).ok_or(USAGE)? {
        Ask::Measure(selected) => selected,
        Ask::Attempts(seed) => {
            let log = attempts(seed).map_err(|error| format!("{error:?}"))?;
            return out
                .write_all(log.as_bytes())
                .and_then(|()| out.flush())
                .map_err(|error| error.to_string());
        }
    };
    let measured = Campaign::run(selected.first_seed, selected.committees, &ARMS, RESAMPLES)
        .and_then(|mut campaign| campaign.tighten(selected.caps).map(|()| campaign));
    let campaign = measured.map_err(|error| format!("{error:?}"))?;
    let report = if selected.json {
        json(&campaign)
    } else {
        table(&campaign)
    };
    out.write_all(report.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| error.to_string())?;
    // An attack that never works says nothing about the limits.
    if campaign.arms[0].attack_works() {
        Ok(())
    } else {
        Err(
            "the attack does not work even without caps, so this run says nothing about them"
                .into(),
        )
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match run(&args, &mut std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
