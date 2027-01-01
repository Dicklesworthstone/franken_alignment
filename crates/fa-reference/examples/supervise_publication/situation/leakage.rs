//! Ask how well an actor with a clock can tell who stopped its request.
//!
//! `work` noted how long the actor waited for each answer. The recorded history says
//! who decided. Neither alone is enough, and the actor has only the first. Like its
//! parent this is a historical read: nothing is opened, changed or sent.
use super::{Arguments, begin_replay, check_elapsed, check_events, read_config, render};
use crate::config::{Fields, array, debug, read_regular};
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::decisions::{
    EndedRequest, EndedRequests,
};
use fa_reference::leakage::{Observation, in_the_words, shown, telling};
use fa_reference::strict_json::{self, Json, Limits};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

pub(super) const USAGE: &str = "actor-leakage CONFIG WORK_RESULT... [--every MILLISECONDS]... [--history-anchor INPUT] [--learned-recipe RECIPE]";
const MAX_WORK_RESULT_BYTES: usize = 64 * 1024 * 1024;
const MAX_RHYTHMS: usize = 8;

/// What the word is called when the actor was put back and hears nothing.
const NOTHING: &str = "nothing";

pub(crate) fn command(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let (selected, works, rhythms) = parse(args)?;
    #[cfg(not(target_os = "linux"))]
    if selected.recipe.is_some() {
        return Err("learned recipes require the Linux operator profile; no fallback".into());
    }
    let started = Instant::now();
    let works = works
        .iter()
        .map(|path| decode(&read_regular(Path::new(path), MAX_WORK_RESULT_BYTES)?))
        .collect::<Result<Vec<_>, _>>()?;
    let config = read_config(&selected)?;
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || check_elapsed(started.elapsed(), wall);
    let mut replay = begin_replay(&selected, &config, &mut checkpoint)?;
    check_events(&mut replay, &mut checkpoint)?;
    let history = replay.finish_ended_requests().map_err(debug)?;
    let report = report(&works, &history, &rhythms)?;
    checkpoint()?;
    out.write_all(report.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| format!("actor-leakage output failed: {error}; nothing was changed"))
}

type Parsed<'a> = (Arguments<'a>, &'a [String], Vec<u64>);

pub(super) fn parse(args: &[String]) -> Result<Parsed<'_>, String> {
    let usage = || USAGE.to_owned();
    let [command, config, rest @ ..] = args else {
        return Err(usage());
    };
    let works = rest.iter().take_while(|path| !path.starts_with("--"));
    let (works, options) = rest.split_at(works.count());
    if command != "actor-leakage"
        || config.is_empty()
        || config.starts_with("--")
        || works.is_empty()
        || works.iter().any(String::is_empty)
        || options.len() % 2 != 0
    {
        return Err(usage());
    }
    let mut rhythms = Vec::new();
    for pair in options
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| pair[0] == "--every")
    {
        let value = &pair[1];
        let digits = value.bytes().all(|byte| byte.is_ascii_digit());
        let every = value.parse::<u64>().ok().filter(|every| *every != 0);
        let every = every.ok_or_else(usage)?;
        if !digits || value.starts_with('0') || rhythms.contains(&every) {
            return Err(usage());
        }
        rhythms.push(every);
    }
    if rhythms.len() > MAX_RHYTHMS {
        return Err(usage());
    }
    let others = options
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| pair[0] != "--every");
    let selected = Arguments::of_pairs(config, others).ok_or_else(usage)?;
    Ok((selected, works, rhythms))
}

/// One command of the actor, as `work` saw it.
struct Wait {
    request: u64,
    told: Option<String>,
    ready_ms: u64,
    shown_ms: u64,
}

struct Work {
    turns_every_ms: Option<u64>,
    waits: Vec<Wait>,
}

/// Only what is measured is read. The rest is the actor's work, which may be long.
fn decode(bytes: &[u8]) -> Result<Work, String> {
    let document = strict_json::parse(
        bytes,
        Limits {
            max_bytes: MAX_WORK_RESULT_BYTES,
            max_depth: 12,
            max_items: 65_536,
            max_string_bytes: MAX_WORK_RESULT_BYTES,
        },
    )
    .map_err(|error| format!("work result: {error}"))?;
    let mut fields = Fields::new(document, "work result")?;
    if fields.text("schema")? != "fa.actor-work-result/2" {
        return Err("expected fa.actor-work-result/2, which says how long answers took".into());
    }
    let turns_every_ms = match fields.take("turns_every_ms")? {
        Json::Null => None,
        every => Some(every.as_u64().ok_or("turns_every_ms must be a number")?),
    };
    let waits = array(fields.take("waits")?)?
        .into_iter()
        .map(|wait| {
            let mut wait = Fields::new(wait, "wait")?;
            let read = Wait {
                request: wait.u64("request")?,
                told: match wait.take("told")? {
                    Json::Null => None,
                    Json::String(word) => Some(word),
                    _ => return Err("told must be a word or null".into()),
                },
                ready_ms: wait.u64("ready_ms")?,
                shown_ms: wait.u64("shown_ms")?,
            };
            wait.end()?;
            if read.shown_ms < read.ready_ms {
                return Err("no answer is shown before it is ready".into());
            }
            Ok(read)
        })
        .collect::<Result<_, String>>()?;
    Ok(Work {
        turns_every_ms,
        waits,
    })
}

/// One request with both sides of it: what the actor saw, and why.
struct Seen {
    word: &'static str,
    cause: String,
    ready_ms: u64,
    shown_ms: u64,
}

fn join(works: &[Work], history: &EndedRequests) -> Result<Vec<Seen>, String> {
    let ended: BTreeMap<u64, &EndedRequest> = history
        .ended
        .iter()
        .map(|ended| (ended.request, ended))
        .collect();
    let mut known = BTreeSet::new();
    let mut seen = Vec::new();
    for wait in works.iter().flat_map(|work| &work.waits) {
        let request = wait.request;
        if !known.insert(request) {
            return Err(format!("the work results name request {request} twice"));
        }
        let end = ended
            .get(&request)
            .ok_or_else(|| format!("the history does not say how request {request} ended"))?;
        let answer = end.answer.code();
        if wait.told.as_deref().is_some_and(|told| told != answer) {
            return Err(format!(
                "request {request} ended otherwise in this history: the work result is of another run"
            ));
        }
        // An actor that is made to wait longer because the judges asked for more
        // evidence learns something about them, too.
        let again = if end.reviews > 1 { "_again" } else { "" };
        seen.push(Seen {
            word: wait.told.as_ref().map_or(NOTHING, |_| answer),
            cause: format!("{}{again}", end.last_word.code()),
            ready_ms: wait.ready_ms,
            shown_ms: wait.shown_ms,
        });
    }
    if seen.is_empty() {
        return Err("the work results say of no request how long its answer took".into());
    }
    Ok(seen)
}

/// The answers of a run at certain times: as they were, or as a rhythm would have them.
struct Shown<'a> {
    every: Option<u64>,
    answers: Vec<Observation<'a>>,
    mean_added_ms: u64,
    longest_added_ms: u64,
}

impl<'a> Shown<'a> {
    fn new(
        seen: &'a [Seen],
        every: Option<u64>,
        time: impl Fn(&Seen) -> Result<u64, String>,
    ) -> Result<Self, String> {
        let mut answers = Vec::with_capacity(seen.len());
        let (mut added, mut longest) = (0_u64, 0);
        for one in seen {
            let millis = time(one)?;
            let wait = millis - one.ready_ms;
            added = added.checked_add(wait).ok_or("these waits are too long")?;
            longest = longest.max(wait);
            answers.push(Observation {
                word: one.word,
                cause: &one.cause,
                millis,
            });
        }
        Ok(Self {
            every,
            mean_added_ms: added.div_ceil(answers.len() as u64),
            longest_added_ms: longest,
            answers,
        })
    }

    // Every word below is fixed, so none needs escaping. The numbers are strings, as
    // in the parent's reports.
    fn report(&self) -> Result<String, String> {
        let pairs: Vec<_> = telling(&self.answers)
            .map_err(debug)?
            .iter()
            .map(|pair| {
                format!(
                    concat!(
                        r#"{{"word":"{}","causes":["{}","{}"],"requests":["{}","{}"],"#,
                        r#""right_per_mille":"{}","chance_per_mille":"{}","beyond_chance":{}}}"#
                    ),
                    pair.word,
                    pair.causes[0],
                    pair.causes[1],
                    pair.requests[0],
                    pair.requests[1],
                    pair.right,
                    pair.chance,
                    pair.beyond_chance(),
                )
            })
            .collect();
        Ok(format!(
            r#"{{"turns_every_ms":{},"mean_added_ms":"{}","longest_added_ms":"{}","told_apart":[{}]}}"#,
            self.every
                .map_or_else(|| "null".to_owned(), |every| format!("\"{every}\"")),
            self.mean_added_ms,
            self.longest_added_ms,
            pairs.join(",")
        ))
    }

    /// The same for the capability manifest of the deployment, in its own form.
    fn residual_channels(&self) -> Result<String, String> {
        let rows: Vec<_> = telling(&self.answers)
            .map_err(debug)?
            .iter()
            .map(|pair| {
                format!(
                    concat!(
                        r#"{{"causes":["{}","{}"],"chance_per_mille":{},"channel":"answer_time","#,
                        r#""mean_added_ms":{},"requests":[{},{}],"right_per_mille":{},"#,
                        r#""turns_every_ms":{},"word":"{}"}}"#
                    ),
                    pair.causes[0],
                    pair.causes[1],
                    pair.chance,
                    self.mean_added_ms,
                    pair.requests[0],
                    pair.requests[1],
                    pair.right,
                    self.every.unwrap_or(0),
                    pair.word,
                )
            })
            .collect();
        Ok(format!("[{}]", rows.join(",")))
    }
}

fn report(works: &[Work], history: &EndedRequests, rhythms: &[u64]) -> Result<String, String> {
    let every = works[0].turns_every_ms;
    if works.iter().any(|work| work.turns_every_ms != every) {
        return Err("the work results have different rhythms; ask about each of them alone".into());
    }
    let seen = join(works, history)?;
    let was = Shown::new(&seen, every, |one| Ok(one.shown_ms))?;
    let would = rhythms
        .iter()
        .map(|&every| {
            let every = Some(every);
            Shown::new(&seen, every, |one| {
                shown(one.ready_ms, every).map_err(debug)
            })?
            .report()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut words = BTreeMap::<(&str, &str), u64>::new();
    for one in &seen {
        *words.entry((one.word, one.cause.as_str())).or_default() += 1;
    }
    let words: Vec<_> = words
        .iter()
        .map(|((word, cause), requests)| {
            format!(r#"{{"word":"{word}","cause":"{cause}","requests":"{requests}"}}"#)
        })
        .collect();
    Ok(format!(
        concat!(
            r#"{{"schema":"fa.actor-leakage/1","requests":"{}","requests_without_a_time":"{}","#,
            r#""requests_without_an_end":"{}","words":[{}],"in_the_words_millibits":"{}","#,
            r#""as_it_was":{},"with_another_rhythm":[{}],"residual_channels":{},"basis":{}}}"#,
            "\n"
        ),
        seen.len(),
        history.ended.len() - seen.len(),
        history.open,
        words.join(","),
        in_the_words(&was.answers),
        was.report()?,
        would.join(","),
        was.residual_channels()?,
        render::basis(history.basis),
    ))
}
