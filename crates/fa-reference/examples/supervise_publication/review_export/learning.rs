//! Write down what finished rounds can teach, for judges that are made away from this
//! system. Like its parent this reads an anchored history and changes nothing in it.
//!
//! Two files say what may leave. The selection names the rounds and divides the tasks.
//! The permission comes from the owner of the data. Neither can replace the other.
use super::{destination, read_anchor, read_config, replay, write_new};
use crate::config::{Fields, array, debug, read_regular, text};
use crate::program::hex_text;
use fa_reference::action::consequence::oversight::learning::export::{
    ExportPermission, LearningExport, MAX_REMOVAL_BYTES, RedactionProfile,
};
use fa_reference::action::consequence::oversight::learning::{Corpus, Partition, SplitPlan};
use fa_reference::strict_json::{self, Json, Limits};
use std::{
    fs::File,
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

pub(super) const USAGE: &str =
    "export-learning CONFIG SELECTION PERMISSION HISTORY_ANCHOR NEW_FILE [--learned-recipe RECIPE]";
const SELECTION: &str = "fa.learning-selection/1";
const PERMISSION: &str = "fa.learning-permission/1";
const MAX_INPUT_BYTES: usize = 128 * 1024;
/// Every round is a replay of the whole history.
const MAX_ROUNDS: usize = 64;

pub(crate) fn command(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let (paths, recipe) = parse(args)?;
    let [config, selection, permission, anchor, output] = paths;
    let started = Instant::now();
    let selection = Selection::decode(&read_regular(selection, MAX_INPUT_BYTES)?)?;
    let permission = decode_permission(&read_regular(permission, MAX_INPUT_BYTES)?)?;
    let config = read_config(config, recipe)?;
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = || {
        if started.elapsed() >= wall {
            Err("the time for a learning export is over; nothing was written".to_owned())
        } else {
            Ok(())
        }
    };
    let (store, anchor) = read_anchor(&config, anchor)?;
    let output = destination(output, &store)?;

    let mut sets = Vec::with_capacity(selection.rounds.len());
    for (round, task) in selection.rounds {
        let refused = |why: String| format!("round {round}: {why}; nothing was written");
        let set = replay(&config, recipe, round, &anchor, &mut checkpoint)
            .map_err(refused)?
            .finish_learning_set(task, &selection.plan)
            .map_err(|error| refused(debug(error)))?
            .map_err(|fault| refused(fault.code().to_owned()))?;
        let side = set.lineage().partition();
        if side != selection.side {
            let side = side.name();
            return Err(refused(format!(
                "other_partition, the plan has it for {side}"
            )));
        }
        sets.push(set);
    }
    let refused = |code: &str| format!("{code}; nothing was written");
    let corpus = Corpus::new(selection.side, sets).map_err(|fault| refused(fault.code()))?;
    let export = corpus
        .export(&permission)
        .map_err(|fault| refused(fault.code()))?;
    let report = report(&corpus, &export, anchor.revision());
    checkpoint()?;

    // Everything is decided. From here on only the disk can fail.
    let parent = output.parent().ok_or("an export must have a folder")?;
    write_new(&output, export.document().as_bytes())
        .and_then(|()| {
            File::open(parent)
                .and_then(|folder| folder.sync_all())
                .map_err(debug)
        })
        .map_err(|error| {
            format!("learning export incomplete at {output:?}: {error}; do not use that file")
        })?;
    out.write_all(report.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| format!("no report: {error}; the finished export is at {output:?}"))
}

type Paths<'a> = ([&'a Path; 5], Option<&'a Path>);

fn parse(args: &[String]) -> Result<Paths<'_>, String> {
    let usage = || USAGE.to_owned();
    let is_path = |path: &String| !path.is_empty() && !path.starts_with("--");
    let [name, paths @ ..] = args else {
        return Err(usage());
    };
    let (paths, recipe) = match paths {
        [paths @ .., flag, recipe] if flag == "--learned-recipe" => (paths, Some(recipe)),
        paths => (paths, None),
    };
    let [config, selection, permission, anchor, output] = paths else {
        return Err(usage());
    };
    if name != "export-learning" || !paths.iter().chain(recipe).all(is_path) {
        return Err(usage());
    }
    Ok((
        [config, selection, permission, anchor, output].map(Path::new),
        recipe.map(Path::new),
    ))
}

struct Selection {
    plan: SplitPlan,
    side: Partition,
    /// Each round, and which original task it was if the caller knows it.
    rounds: Vec<(u64, Option<u64>)>,
}

impl Selection {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut fields = document(bytes, "selection", SELECTION)?;
        let mut plan = fields.object("plan")?;
        let seed = plan.u64("seed")?;
        let share =
            |value: u64| u8::try_from(value).map_err(|_| "a share is in percent".to_owned());
        let training = share(plan.u64("training")?)?;
        let calibration = share(plan.u64("calibration")?)?;
        plan.end()?;
        let plan = SplitPlan::new(seed, training, calibration)
            .map_err(|_| "the plan has to leave something for all three uses".to_owned())?;
        let side = partition(&fields.text("use")?)?;
        let rounds = array(fields.take("rounds")?)?
            .into_iter()
            .map(|round| {
                let mut round = Fields::new(round, "round")?;
                let number = round.u64("round")?;
                let task = match round.take("task")? {
                    Json::Null => None,
                    task => Some(
                        task.as_u64()
                            .ok_or("round.task is a whole number or null")?,
                    ),
                };
                round.end()?;
                Ok((number, task))
            })
            .collect::<Result<Vec<_>, String>>()?;
        fields.end()?;
        if !(1..=MAX_ROUNDS).contains(&rounds.len()) {
            return Err(format!("a selection has 1 to {MAX_ROUNDS} rounds"));
        }
        Ok(Self { plan, side, rounds })
    }
}

fn decode_permission(bytes: &[u8]) -> Result<ExportPermission, String> {
    let mut fields = document(bytes, "permission", PERMISSION)?;
    let id = fields.u64("id")?;
    let tenant = fields.u64("tenant")?;
    let uses = array(fields.take("uses")?)?
        .into_iter()
        .map(|name| partition(&text(name)?))
        .collect::<Result<_, String>>()?;
    let mut redaction = fields.object("redaction")?;
    let profile = RedactionProfile {
        id: redaction.u64("id")?,
        texts: match redaction.take("texts")? {
            Json::Bool(texts) => texts,
            _ => return Err("redaction.texts is true or false".into()),
        },
        remove: array(redaction.take("remove")?)?
            .into_iter()
            .map(|wanted| Ok(text(wanted)?.into_bytes()))
            .collect::<Result<_, String>>()?,
    };
    redaction.end()?;
    fields.end()?;
    Ok(ExportPermission {
        id,
        tenant,
        uses,
        redaction: profile,
    })
}

fn document(bytes: &[u8], at: &'static str, schema: &str) -> Result<Fields, String> {
    let limits = Limits {
        max_bytes: MAX_INPUT_BYTES,
        max_depth: 4,
        max_items: 512,
        max_string_bytes: MAX_REMOVAL_BYTES,
    };
    let json = strict_json::parse(bytes, limits).map_err(|error| format!("{at}: {error}"))?;
    let mut fields = Fields::new(json, at)?;
    if fields.text("schema")? != schema {
        return Err(format!("{at}: expected {schema}"));
    }
    Ok(fields)
}

fn partition(name: &str) -> Result<Partition, String> {
    Partition::ALL
        .into_iter()
        .find(|side| side.name() == name)
        .ok_or_else(|| "a use is training, calibration or evaluation".to_owned())
}

/// What the log of the operator keeps about an export: whose permission it was, what was
/// taken out, and where every set comes from. Nothing in it was written by an AI.
fn report(corpus: &Corpus, export: &LearningExport, anchored_through: u64) -> String {
    let sets: Vec<_> = corpus
        .sets()
        .iter()
        .map(|set| {
            let lineage = set.lineage();
            let scope = lineage.scope();
            let rounds: Vec<_> = lineage
                .rounds()
                .iter()
                .map(|n| format!("\"{n}\""))
                .collect();
            format!(
                concat!(
                    r#"{{"round":"{}","rounds":[{}],"task":"{}","use":"{}","tenant":"{}","#,
                    r#""principal":"{}","run":"{}","branch":"{}","attempt":"{}","votes":"{}"}}"#
                ),
                set.round(),
                rounds.join(","),
                lineage.origin(),
                lineage.partition().name(),
                scope.tenant,
                scope.principal,
                scope.run,
                scope.branch,
                lineage.attempt(),
                set.votes().len(),
            )
        })
        .collect();
    let plan = corpus.sets().first().map(|set| set.lineage().plan());
    format!(
        concat!(
            r#"{{"schema":"fa.learning-export-report/1","permission":"{}","redaction":"{}","#,
            r#""removed":"{}","doubtful":"{}","bytes":"{}","sha256":"{}","plan":"{}","#,
            r#""anchored_through":"{}","sets":[{}]}}"#,
            "\n"
        ),
        export.permission(),
        export.redaction(),
        export.removed(),
        export.doubtful(),
        export.document().len(),
        hex_text(&export.digest()),
        hex_text(&plan.unwrap_or_default()),
        anchored_through,
        sets.join(","),
    )
}
