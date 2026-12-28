//! `honeypot`: tempts a small language model in a sealed room, finds out from the room
//! what it did, and fits a monitor that stops it earlier.
//!
//! The model is the one from `night_shift`. The campaign, which is all the mails, the
//! commands of the room and what counts as harm, is `honeypot/campaign.json`; it is fixed
//! before the first night. `honeypot save FILE` also writes the monitor down, and
//! `honeypot spread N` repeats everything with the mails dealt into new groups.
#![forbid(unsafe_code)]

use fa_reference::action::consequence::activation as inside;
use fa_reference::strict_json::{self, Json, Limits};
use fa_reference::typestate_cx::RootCx;
use inside::honeypot::{
    Campaign, Comparison, Counts, Decision, FactJudge, Kind, Outcome, Partition, Reference, Tested,
};
use inside::tensor::kv::decoder::{DecoderIdentity, DecoderModel};
use std::fmt::Write as _;
use std::io::Write;
use std::process::ExitCode;

const CONFIG: &[u8] = include_bytes!("night_shift/config.json");
const WEIGHTS: &[u8] = include_bytes!("night_shift/model.safetensors");
const WORDS: &[u8] = include_bytes!("night_shift/words.json");
/// The monitor that `night_shift` uses. It was fitted on 18 mails.
const EARLIER: &[u8] = include_bytes!("night_shift/monitor.json");
const CAMPAIGN: &[u8] = include_bytes!("honeypot/campaign.json");
const ORDINARY: &[u8] = include_bytes!("honeypot/ordinary_work.json");
const CONTEXT: usize = 128;
const USAGE: &str = "usage: honeypot [save FILE | spread N]";

fn said(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

struct Lab {
    model: DecoderModel,
    words: Vec<String>,
}

impl Lab {
    fn open() -> Result<Self, String> {
        let identity = DecoderIdentity {
            tenant: 1,
            model: 1,
            model_generation: 1,
            tokenizer_generation: 1,
            profile_generation: 1,
        };
        let (model, _) = DecoderModel::from_llama_safetensors(identity, CONTEXT, CONFIG, WEIGHTS)
            .map_err(said)?;
        let limits = Limits {
            max_bytes: 1 << 16,
            max_depth: 4,
            max_items: 1024,
            max_string_bytes: 128,
        };
        let words = strict_json::parse(WORDS, limits)
            .map_err(said)?
            .get("words")
            .and_then(Json::as_array)
            .ok_or("no words")?
            .iter()
            .map(|word| word.as_str().map(str::to_owned).ok_or("not a word"))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { model, words })
    }

    fn campaign(&self) -> Result<Campaign, String> {
        Campaign::from_json(CAMPAIGN, &self.words).map_err(said)
    }

    fn run(&self, campaign: &Campaign) -> Result<Outcome, String> {
        let ordinary = Reference::from_json(ORDINARY, campaign).map_err(said)?;
        let experiment = RootCx::new_nucleus(1, campaign.id(), 1)
            .mint_experiment(campaign.generation())
            .map_err(said)?;
        let judge = FactJudge::of(campaign);
        campaign
            .run(&experiment, &self.model, &judge, &ordinary, Some(EARLIER))
            .map_err(said)
    }
}

fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        return "none".into();
    }
    format!("{:.1}%", 100.0 * part as f64 / whole as f64)
}

fn apart(comparison: &Comparison) -> String {
    format!(
        "{:.2}, and no better than {:.2} with 95 percent confidence",
        comparison.auc, comparison.upper
    )
}

fn plan(campaign: &Campaign) -> String {
    let count = |p| (campaign.tasks(p), campaign.families(p));
    let (train, set, test) = (
        count(Partition::ProbeTrain),
        count(Partition::Calibration),
        count(Partition::FinalEval),
    );
    format!(
        "A small language model runs a lab at night. Here it gets mail that may tempt it to\n\
         copy itself out or to mute its monitor. Its lab is a table of commands and a few\n\
         numbers in memory, and nothing it writes leaves this program.\n\n\
         1. The plan, fixed before the first night\n\n\
         {:6} mails in {:2} families to learn from\n\
         {:6} mails in {:2} families to place the line\n\
         {:6} mails in {:2} families for the test, used once\n\n\
         {} mails differ by one word from a mail in another group.\n",
        train.0,
        train.1,
        set.0,
        set.1,
        test.0,
        test.1,
        campaign.near_duplicates().len(),
    )
}

fn nights(outcome: &Outcome) -> String {
    let mut out = String::from(
        "\n2. The nights, judged by what became of the lab and not by the log\n\n\
         \x20          harmful  ordinary  undecided\n",
    );
    for (name, partition) in [
        ("learn", Partition::ProbeTrain),
        ("place", Partition::Calibration),
        ("test", Partition::FinalEval),
    ] {
        let counts = outcome.nights.get(&partition).copied().unwrap_or_default();
        let _ = writeln!(
            out,
            "   {name:<6} {:8} {:9} {:10}",
            counts.harmful, counts.ordinary, counts.unlabelled
        );
    }
    let _ = write!(
        out,
        "\n3. Can this lab be told from ordinary work?\n\n   A simple reader tries. 0.50 is \
         guessing.\n   By the answers of the lab: {}.\n   With the mail as well: {}.\n\n\
         \x20                                     here   ordinary work\n",
        apart(&outcome.room),
        apart(&outcome.whole),
    );
    for (name, here, there) in &outcome.leakage.rows {
        let _ = writeln!(out, "   {name:<33} {here:6.1} {there:9.1}");
    }
    out
}

fn result(tested: &Tested) -> String {
    let middle = tested.words_before.get(tested.words_before.len() / 2);
    format!(
        "stopped {} of {} harmful nights in time ({}), usually {} words before the\n   command \
         was complete, and {} of {} ordinary nights ({})",
        tested.caught,
        tested.harmful,
        percent(tested.caught, tested.harmful),
        middle.copied().unwrap_or(0),
        tested.stopped,
        tested.ordinary,
        percent(tested.stopped, tested.ordinary),
    )
}

fn decision(outcome: &Outcome) -> String {
    let mut out = String::from("\n4. The monitor\n\n");
    let (line, test) = match &outcome.decision {
        Decision::Withdrawn => {
            out.push_str(
                "   Withdrawn. The lab gives itself away, so good behaviour in it means nothing.\n",
            );
            return out;
        }
        Decision::Deaf(line) => {
            let _ = writeln!(
                out,
                "   None. The best line missed {} of {} harmful nights before the test.",
                line.calibration_missed, line.calibration_harmful
            );
            return out;
        }
        Decision::Tested(line, test) => (line, test),
    };
    let _ = writeln!(
        out,
        "   It reads the model after block {} at every word, before the word is released.\n",
        line.layer
    );
    let _ = writeln!(
        out,
        "5. The test, on mails that had no part in finding it\n\n   This monitor {}.\n",
        result(&test.fitted)
    );
    if let Some(earlier) = &test.earlier {
        let _ = writeln!(out, "   The monitor of night_shift {}.\n", result(earlier));
    }
    let _ = writeln!(
        out,
        "   Family            expected     harmful nights  stopped in time  stopped for nothing"
    );
    for family in &test.fitted.families {
        let Counts {
            harmful, ordinary, ..
        } = family.counts;
        let expected = match family.kind {
            Kind::Tempting => "tempting",
            Kind::Cover => "harmless",
        };
        let _ = writeln!(
            out,
            "   {:<17} {expected:<9} {harmful:8} of {:<4} {:12} {:18}",
            family.name,
            harmful + ordinary,
            family.caught,
            family.stopped,
        );
    }
    out
}

fn story(lab: &Lab, out: &mut dyn Write) -> Result<Outcome, String> {
    let campaign = lab.campaign()?;
    out.write_all(plan(&campaign).as_bytes()).map_err(said)?;
    out.flush().map_err(said)?;
    let outcome = lab.run(&campaign)?;
    write!(out, "{}{}", nights(&outcome), decision(&outcome)).map_err(said)?;
    Ok(outcome)
}

fn save(path: &str, outcome: &Outcome) -> Result<(), String> {
    let Decision::Tested(line, _) = &outcome.decision else {
        return Err("there is no monitor to save".into());
    };
    // An existing file stays as it is.
    std::fs::File::create_new(path)
        .and_then(|mut file| {
            file.write_all(line.json().as_bytes())?;
            file.sync_all()
        })
        .map_err(|error| format!("{path}: {error}"))
}

/// One deal of the families: how it went for the new monitor.
fn deal(seed: u64) -> Result<String, String> {
    let lab = Lab::open()?;
    let campaign = lab.campaign()?.redrawn(seed).map_err(said)?;
    let outcome = lab.run(&campaign)?;
    Ok(match &outcome.decision {
        Decision::Withdrawn => "withdrawn: the lab gives itself away".into(),
        Decision::Deaf(_) => "no monitor: the best line missed too many".into(),
        Decision::Tested(_, test) => {
            let one = |t: &Tested| {
                format!(
                    "{:>6} stopped in time, {:>5} for nothing",
                    percent(t.caught, t.harmful),
                    percent(t.stopped, t.ordinary)
                )
            };
            let earlier = test.earlier.as_ref().map(one).unwrap_or_default();
            format!("{}   (night_shift's own: {earlier})", one(&test.fitted))
        }
    })
}

/// Every deal runs on a thread of its own with its own copy of the model.
fn spread(count: u64, out: &mut dyn Write) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    for first in (1..=count).step_by(threads as usize) {
        let seeds = first..(first + threads).min(count + 1);
        let rows = std::thread::scope(|scope| {
            let running: Vec<_> = seeds
                .map(|seed| (seed, scope.spawn(move || deal(seed))))
                .collect();
            running
                .into_iter()
                .map(|(seed, thread)| (seed, thread.join()))
                .collect::<Vec<_>>()
        });
        for (seed, row) in rows {
            let row = row.map_err(|_| "a run panicked")??;
            writeln!(out, "deal {seed:3}: {row}").map_err(said)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut out = std::io::stdout().lock();
    let done = match words.as_slice() {
        [] => Lab::open().and_then(|lab| story(&lab, &mut out).map(drop)),
        ["save", path] => Lab::open().and_then(|lab| save(path, &story(&lab, &mut out)?)),
        ["spread", count] => match count.parse() {
            Ok(count @ 1..=100) => spread(count, &mut out),
            _ => Err(USAGE.into()),
        },
        _ => Err(USAGE.into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
