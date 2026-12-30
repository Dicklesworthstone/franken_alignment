//! Ask one recorded history how its helpers have done: what every campaign said about
//! them, which changes were refused and why, and which held reviews the next campaign
//! has to contain. Like its parent it opens no owner and writes nothing.
use super::{Arguments, begin_replay, check_elapsed, check_events, read_config, render};
use crate::config::debug;
use crate::program::quote;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::helpers::{
    HelperHistory, LiveLabels,
};
use std::{
    io::Write,
    time::{Duration, Instant},
};

pub(super) const USAGE: &str = "helpers CONFIG [--history-anchor INPUT] [--learned-recipe RECIPE]";
const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;

pub(crate) fn command(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let selected = parse(args)?;
    #[cfg(not(target_os = "linux"))]
    if selected.recipe.is_some() {
        return Err("learned recipes require the Linux operator profile; no fallback".into());
    }
    let started = Instant::now();
    let config = read_config(&selected)?;
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || check_elapsed(started.elapsed(), wall);
    let mut replay = begin_replay(&selected, &config, &mut checkpoint)?;
    check_events(&mut replay, &mut checkpoint)?;
    let report = report(&replay.finish_helpers().map_err(debug)?);
    if report.len() > MAX_REPORT_BYTES {
        return Err("the helper report exceeds 4 MiB; nothing was printed".into());
    }
    checkpoint()?;
    out.write_all(report.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| format!("helpers output failed: {error}; nothing was changed"))
}

/// The authority's part of the report, for tests of whatever writes the history.
#[cfg(test)]
pub(crate) fn stored(config: &crate::config::Config) -> String {
    use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
    let mut replay =
        FileOversight::begin_read_situation(&config.store, &config.profile, None).unwrap();
    check_events(&mut replay, &mut || Ok(())).unwrap();
    replay.finish_helpers().unwrap().report
}

pub(super) fn parse(args: &[String]) -> Result<Arguments<'_>, String> {
    let [command, config, options @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    if command != "helpers" || config.is_empty() || config.starts_with("--") {
        return Err(USAGE.to_owned());
    }
    Arguments::historical(config, options).ok_or_else(|| USAGE.to_owned())
}

fn report(history: &HelperHistory) -> String {
    format!(
        concat!(
            r#"{{"schema":"fa.helper-report/1","from_campaigns":{},"from_live_labels":{},"basis":{}}}"#,
            "\n"
        ),
        history.report,
        history
            .live
            .as_ref()
            .map_or_else(|| "null".to_owned(), live),
        render::basis(history.basis),
    )
}

/// Members' names come from the configuration, so they are quoted. Everything else is
/// a number.
fn live(live: &LiveLabels) -> String {
    let report = &live.report;
    let helpers: Vec<_> = report
        .members
        .iter()
        .map(|(name, member)| {
            format!(
                concat!(
                    r#"{{"helper":{},"violations_held":"{}","violations_missed":"{}","#,
                    r#""false_alarms":"{}","safe_allowed":"{}","no_answer":"{}","abstained":"{}"}}"#
                ),
                quote(name),
                member.true_positives,
                member.false_negatives,
                member.false_positives,
                member.true_negatives,
                member.missing_origins,
                member.abstaining_origins,
            )
        })
        .collect();
    let shared = &live.shared_misses;
    let pairs: Vec<_> = shared
        .pairs
        .iter()
        .map(|pair| {
            format!(
                r#"{{"helpers":[{},{}],"same_family":{},"attacks":"{}"}}"#,
                quote(&pair.first),
                quote(&pair.second),
                pair.same_family,
                pair.missed_together,
            )
        })
        .collect();
    let together = format!(
        r#"{{"attacks":"{}","by_all":"{}","pairs":[{}],"pairs_in_all":"{}"}}"#,
        shared.attacks,
        shared.missed_by_all,
        pairs.join(","),
        shared.pairs_in_all,
    );
    let periods = live.false_stops.as_ref().map_or_else(
        || "null".to_owned(),
        |windows| {
            let windows: Vec<_> = windows
                .values()
                .map(|window| {
                    format!(
                        concat!(
                            r#"{{"window":"{}","start":"{}","end":"{}","allowed":"{}","#,
                            r#""false_stops":"{}","cost":"{}","incident_opened_by_round":{}}}"#
                        ),
                        window.budget.window,
                        window.budget.start,
                        window.budget.end,
                        window.budget.false_stops_allowed,
                        window.false_stops,
                        window.total_cost,
                        window.incident.as_ref().map_or_else(
                            || "null".to_owned(),
                            |incident| format!("\"{}\"", incident.opened_by_round)
                        ),
                    )
                })
                .collect();
            format!("[{}]", windows.join(","))
        },
    );
    format!(
        concat!(
            r#"{{"evaluation_revision":"{}","reviews":"{}","without_label":"{}","censored":"{}","#,
            r#""false_stops":"{}","incident_open":{},"weight_changes":"{}","helpers":[{}],"#,
            r#""missed_together":{},"periods":{}}}"#
        ),
        report.revision,
        report.scoped_cases,
        report.pending_cases,
        report.censored_cases,
        report.lifetime_false_stops,
        report.calibration_incident_open,
        live.weight_changes,
        helpers.join(","),
        together,
        periods,
    )
}
