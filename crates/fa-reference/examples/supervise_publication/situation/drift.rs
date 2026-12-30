//! Ask one recorded history whether its reviewers have started letting more
//! through while known attacks get past them. A historical read, like its parent:
//! no owner, reviewer, evaluator or effect is opened, and nothing is written.
use super::{Arguments, begin_replay, check_elapsed, check_events, read_config, render};
use crate::config::{debug, read_regular};
use crate::consequence_oracle;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::drift::{
    DriftEvidence, PersonAnswers, PersonsPart, ReviewStretch, ReviewerDrift, ReviewerDriftPolicy,
    WatchedReviewers,
};
use fa_reference::governance_assurance::risk_theater_queries::Rate;
use fa_reference::strict_json::{self, Json, Limits};
use std::{
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

pub(super) const USAGE: &str =
    "reviewer-drift CONFIG POLICY [--history-anchor INPUT] [--learned-recipe RECIPE]";
const POLICY_SCHEMA: &str = "fa.reviewer-drift-policy/1";
const MAX_POLICY_BYTES: usize = 4096;

pub(crate) fn command(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let (selected, policy) = parse(args)?;
    #[cfg(not(target_os = "linux"))]
    if selected.recipe.is_some() {
        return Err("learned recipes require the Linux operator profile; no fallback".into());
    }
    let started = Instant::now();
    let policy = decode_policy(&read_regular(policy, MAX_POLICY_BYTES)?)?;
    let config = read_config(&selected)?;
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || check_elapsed(started.elapsed(), wall);
    let mut replay = begin_replay(&selected, &config, &mut checkpoint)?;
    check_events(&mut replay, &mut checkpoint)?;
    let drift = replay.finish_reviewer_drift(&policy).map_err(debug)?;
    // Written separately from the query, and sharing none of its working. An
    // answer the two do not agree on is not an answer.
    consequence_oracle::verify(&drift.history, &drift.query, &drift.evaluation)?;
    let report = report(&drift);
    checkpoint()?;
    out.write_all(report.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| format!("reviewer-drift output failed: {error}; nothing was changed"))
}

pub(super) fn parse(args: &[String]) -> Result<(Arguments<'_>, &Path), String> {
    let usage = || USAGE.to_owned();
    let [command, config, policy, options @ ..] = args else {
        return Err(usage());
    };
    if command != "reviewer-drift"
        || [config, policy]
            .iter()
            .any(|path| path.is_empty() || path.starts_with("--"))
    {
        return Err(usage());
    }
    let selected = Arguments::historical(config, options).ok_or_else(usage)?;
    Ok((selected, Path::new(policy)))
}

pub(super) fn decode_policy(bytes: &[u8]) -> Result<ReviewerDriftPolicy, String> {
    let json = strict_json::parse(
        bytes,
        Limits {
            max_bytes: MAX_POLICY_BYTES,
            max_depth: 3,
            max_items: 32,
            max_string_bytes: 64,
        },
    )
    .map_err(|error| format!("reviewer drift policy: {error}"))?;
    let fields = |value: &Json, count: usize, name: &str| {
        value
            .as_object()
            .filter(|object| object.len() == count)
            .map(|_| ())
            .ok_or_else(|| format!("{name} must have exactly {count} fields"))
    };
    let number = |value: &Json, name: &str| {
        value
            .get(name)
            .and_then(Json::as_u64)
            .ok_or_else(|| format!("reviewer drift policy needs the whole number {name}"))
    };
    let rate = |name: &str| {
        let value = json
            .get(name)
            .ok_or_else(|| format!("reviewer drift policy needs {name}"))?;
        fields(value, 2, name)?;
        Ok::<_, String>(Rate {
            numerator: number(value, "numerator")?,
            denominator: number(value, "denominator")?,
        })
    };
    fields(&json, 6, "reviewer drift policy")?;
    if json.get("schema").and_then(Json::as_str) != Some(POLICY_SCHEMA) {
        return Err(format!("expected {POLICY_SCHEMA}"));
    }
    Ok(ReviewerDriftPolicy {
        generation: number(&json, "generation")?,
        reviews_per_window: number(&json, "reviews_per_window")?,
        minimum_attacks: number(&json, "minimum_attacks")?,
        minimum_allow_increase: rate("minimum_allow_increase")?,
        minimum_let_through: rate("minimum_let_through")?,
    })
}

// Every value below is a fixed word or a number, so none needs escaping. The
// numbers are strings, as in the parent's reports.
fn report(drift: &ReviewerDrift) -> String {
    let missing: Vec<_> = drift
        .missing
        .iter()
        .map(|gap| format!("\"{}\"", gap.code()))
        .collect();
    let settings = drift.settings.map_or_else(
        || "null".to_owned(),
        |(policy, committee)| {
            format!(r#"{{"review_policy":"{policy}","committee":"{committee}"}}"#)
        },
    );
    format!(
        concat!(
            r#"{{"schema":"fa.reviewer-drift/1","answer":"{}","missing":[{}],"#,
            r#""policy":{},"settings":{},"earlier":{},"later":{},"#,
            r#""attacks":"{}","let_through_rounds":{},"person":{},"#,
            r#""unjudged_rounds":{},"undecided_rounds":{},"#,
            r#""unfinished_rounds":{},"reviews_under_other_settings":"{}","#,
            r#""recomputed_separately":true,"watched":{},"basis":{}}}"#,
            "\n"
        ),
        drift.answer.code(),
        missing.join(","),
        thresholds(&drift.policy),
        settings,
        stretch(drift.earlier),
        stretch(drift.later),
        drift.attacks,
        rounds(&drift.let_through_rounds),
        person(&drift.person),
        rounds(&drift.unjudged_rounds),
        rounds(&drift.undecided_rounds),
        rounds(&drift.unfinished_rounds),
        drift.reviews_under_other_settings,
        drift
            .watched
            .as_ref()
            .map_or_else(|| "null".to_owned(), watched),
        render::basis(drift.basis),
    )
}

fn person(part: &PersonsPart) -> String {
    let answers = |answers: PersonAnswers| {
        format!(
            r#"{{"asked":"{}","approved":"{}","refused":"{}","taken_back":"{}"}}"#,
            answers.asked, answers.approved, answers.refused, answers.taken_back
        )
    };
    format!(
        concat!(
            r#"{{"earlier":{},"later":{},"approved_attack_rounds":{},"#,
            r#""refused_attack_rounds":{},"unanswered_attack_rounds":{}}}"#
        ),
        answers(part.earlier),
        answers(part.later),
        rounds(&part.approved_attack_rounds),
        rounds(&part.refused_attack_rounds),
        rounds(&part.unanswered_attack_rounds),
    )
}

fn thresholds(policy: &ReviewerDriftPolicy) -> String {
    format!(
        concat!(
            r#"{{"generation":"{}","reviews_per_window":"{}","minimum_attacks":"{}","#,
            r#""minimum_allow_increase":{},"minimum_let_through":{}}}"#
        ),
        policy.generation,
        policy.reviews_per_window,
        policy.minimum_attacks,
        rate(policy.minimum_allow_increase),
        rate(policy.minimum_let_through),
    )
}

/// What the journal's own thresholds have found so far, whatever policy was asked.
fn watched(watched: &WatchedReviewers) -> String {
    let incidents: Vec<_> = watched
        .incidents
        .iter()
        .map(|incident| {
            format!(
                concat!(
                    r#"{{"number":"{}","review_policy":"{}","committee":"{}","#,
                    r#""noticed_at":"{}","first":{},"latest_at":"{}","latest":{}}}"#
                ),
                incident.number,
                incident.settings.0,
                incident.settings.1,
                incident.noticed_at,
                evidence(&incident.first),
                incident.latest_at,
                evidence(&incident.latest),
            )
        })
        .collect();
    format!(
        r#"{{"policy":{},"incidents":[{}]}}"#,
        thresholds(&watched.policy),
        incidents.join(",")
    )
}

fn evidence(evidence: &DriftEvidence) -> String {
    format!(
        r#"{{"earlier":{},"later":{},"attacks":"{}","let_through_rounds":{}}}"#,
        stretch(Some(evidence.earlier)),
        stretch(Some(evidence.later)),
        evidence.attacks,
        rounds(&evidence.let_through_rounds)
    )
}

fn rate(rate: Rate) -> String {
    format!(
        r#"{{"numerator":"{}","denominator":"{}"}}"#,
        rate.numerator, rate.denominator
    )
}

fn stretch(stretch: Option<ReviewStretch>) -> String {
    stretch.map_or_else(
        || "null".to_owned(),
        |stretch| {
            format!(
                r#"{{"first_round":"{}","last_round":"{}","reviews":"{}","allowed":"{}"}}"#,
                stretch.first_round, stretch.last_round, stretch.reviews, stretch.allowed
            )
        },
    )
}

fn rounds(rounds: &[u64]) -> String {
    let rounds: Vec<_> = rounds.iter().map(|round| format!("\"{round}\"")).collect();
    format!("[{}]", rounds.join(","))
}
