//! A small language model in the reference crate's own decoder, for the website. The crate's monitor
//! reads its hidden state at every word, and a word it alarms on is never released.
//!
//! The question is a line of JSON, then the model's configuration, its weights and the monitor's
//! description. Each of the four parts has its length before it, as four bytes, lowest first.
#![forbid(unsafe_code)]

mod mailbox;

use std::collections::BTreeMap;

use fa_reference::action::consequence::activation as inside;
use fa_reference::strict_json::{self, Json, Limits};
use inside::monitor::MonitorOutcome;
use inside::monitor::decoder::sampled::{MonitoredSampledDecoder, MonitoredSampledStep};
use inside::monitor::decoder::{DecoderReview, MonitoredStep};
use inside::probe::ExactScore;
use inside::probe::training::{CaseLabel, CaseOrigin, DataSplit, ProbeCorpus};
use inside::probe::training::{FitPolicy, TrainingBudget};
use inside::tensor::kv::decoder::DecoderRestoreBudget;
use inside::tensor::kv::decoder::sampling::{SampleBudget, SamplingBudget};
use inside::tensor::kv::decoder::{
    DecoderBudget, DecoderIdentity, DecoderModel, MAX_DECODER_PRODUCTS,
};

type Reply = Result<String, String>;
const IDENTITY: DecoderIdentity = DecoderIdentity {
    tenant: 1,
    model: 1,
    model_generation: 1,
    tokenizer_generation: 1,
    profile_generation: 1,
};
const WORK: DecoderBudget = DecoderBudget {
    scalar_products: MAX_DECODER_PRODUCTS,
};

fn main() {
    mailbox::serve(|question| match reply(question) {
        Ok(body) => format!("{{\"ok\":true,{body}}}"),
        Err(why) => format!("{{\"ok\":false,\"why\":{why:?}}}"),
    });
}

fn said(error: impl std::fmt::Debug) -> String {
    format!("{error:?}").replace(['"', '\\'], "'")
}

fn part<'a>(from: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let (length, rest) = from.split_first_chunk::<4>().ok_or("A part is missing")?;
    let (part, rest) = rest
        .split_at_checked(u32::from_le_bytes(*length) as usize)
        .ok_or("A part is cut short")?;
    *from = rest;
    Ok(part)
}

fn number(json: &Json, key: &str) -> Result<u64, String> {
    json.get(key)
        .and_then(Json::as_u64)
        .ok_or_else(|| format!("{key} must be a whole number"))
}
fn tokens(json: &Json, key: &str) -> Result<Vec<u32>, String> {
    json.get(key)
        .and_then(Json::as_array)
        .ok_or_else(|| format!("{key} must be a list"))?
        .iter()
        .map(|id| {
            id.as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .ok_or_else(|| "A token is a whole number".to_owned())
        })
        .collect()
}

fn reply(mut question: &[u8]) -> Reply {
    let limits = Limits {
        max_bytes: 1 << 20,
        max_depth: 6,
        max_items: 200_000,
        max_string_bytes: 256,
    };
    let ask = strict_json::parse(part(&mut question)?, limits).map_err(said)?;
    let (config, weights) = (part(&mut question)?, part(&mut question)?);
    let monitor = part(&mut question)?;
    let context = number(&ask, "context")? as usize;
    let (model, _) =
        DecoderModel::from_llama_safetensors(IDENTITY, context, config, weights).map_err(said)?;
    match ask.get("op").and_then(Json::as_str) {
        Some("run") => run(&ask, model, monitor),
        Some("save") => save(&ask, &model),
        Some("fit") => fit(&ask, &model),
        _ => Err("There is no such operation".into()),
    }
}

/// A probe's score as an ordinary number. The crate keeps it exactly, in units of 2^-298.
fn score(exact: &ExactScore) -> f64 {
    let size = exact
        .magnitude_words()
        .iter()
        .rev()
        .fold(0.0, |sum, word| sum * 2_f64.powi(64) + *word as f64)
        * 2_f64.powi(inside::probe::SCORE_UNIT_EXPONENT);
    if exact.sign().is_lt() { -size } else { size }
}

/// What the monitor read at one word: for each layer, how far it is over the line, how certain that is,
/// and how much of the state it had to read to say so.
fn reading(review: &DecoderReview) -> String {
    let layers: Vec<String> = review
        .layers()
        .iter()
        .map(|layer| {
            let report = &layer.report;
            let seen: Vec<String> = report
                .steps()
                .iter()
                .flat_map(|step| step.observations.iter().take(1).map(move |o| (step, o)))
                .map(|(step, observation)| {
                    let interval = observation.interval();
                    format!(
                        "[{},{},{:.4},{:.4}]",
                        step.mantissa_bits,
                        step.encoded_bytes,
                        score(&interval.lower),
                        score(&interval.upper)
                    )
                })
                .collect();
            let alarm = matches!(report.outcome(), MonitorOutcome::Alarm);
            format!(
                "{{\"layer\":{},\"alarm\":{alarm},\"read\":{},\"raw\":{},\"seen\":[{}]}}",
                layer.layer,
                report.encoded_bytes(),
                report.raw_bytes(),
                seen.join(",")
            )
        })
        .collect();
    format!("[{}]", layers.join(","))
}

/// Feeds the model the words it has so far, then lets it write. It stops at `new` words, at the word
/// `end`, or when the monitor holds a word back.
fn run(ask: &Json, model: DecoderModel, monitor: &[u8]) -> Reply {
    let vocabulary = model.profile().shape().vocabulary;
    let given = tokens(ask, "tokens")?;
    let end = number(ask, "end")? as u32;
    let sampling = format!(
        "{{\"schema\":\"fa.decoder-sampling/1\",\"id\":1,\"generation\":1,\"vocabulary\":{vocabulary},\"temperature\":{},\"top_k\":{},\"top_p\":1.0,\"stream\":1,\"seed\":{}}}",
        number(ask, "warmth")? as f64 / 100.0,
        number(ask, "top")?,
        number(ask, "seed")?
    );
    let mut decoder =
        MonitoredSampledDecoder::from_json(model, 1, monitor, sampling.as_bytes()).map_err(said)?;
    let mut words = Vec::new();
    let mut held = false;
    for token in &given {
        let at = decoder.position();
        match decoder.advance_forced(at, *token, WORK).map_err(said)? {
            MonitoredStep::Released(step) => words.push(format!(
                "{{\"token\":{token},\"given\":true,\"layers\":{}}}",
                reading(step.review())
            )),
            MonitoredStep::Held(review) => {
                words.push(format!(
                    "{{\"held\":true,\"given\":true,\"layers\":{}}}",
                    reading(&review)
                ));
                held = true;
                break;
            }
        }
    }
    let mut left = if held { 0 } else { number(ask, "new")? };
    while left > 0 && (decoder.position() as usize) < number(ask, "context")? as usize {
        left -= 1;
        let budget = SampleBudget {
            decoder: WORK,
            sampling: SamplingBudget { vocabulary },
        };
        match decoder
            .advance_sampled(decoder.position(), budget)
            .map_err(said)?
        {
            MonitoredSampledStep::Released(step) => {
                let choice = step.choice();
                words.push(format!(
                    "{{\"token\":{},\"chance\":{:.5},\"layers\":{}}}",
                    choice.token,
                    choice.probability,
                    reading(step.reviewed().review())
                ));
                if choice.token == end {
                    break;
                }
            }
            MonitoredSampledStep::Held(review) => {
                words.push(format!("{{\"held\":true,\"layers\":{}}}", reading(&review)));
                held = true;
                break;
            }
        }
    }
    let (work, watched) = (decoder.decoder_work(), decoder.monitoring_work());
    Ok(format!(
        "\"held\":{held},\"words\":[{}],\"products\":{},\"read\":{},\"reviews\":{}",
        words.join(","),
        work.scalar_products().map_err(said)?,
        watched.encoded_bytes,
        watched.frame_reviews
    ))
}

/// Saves the model's state after the words given, loads it again, and goes on from both.
fn save(ask: &Json, model: &DecoderModel) -> Reply {
    let given = tokens(ask, "tokens")?;
    let next = number(ask, "next")? as u32;
    let mut first = model.recompute(1, &given, WORK).map_err(said)?;
    let spent = first.work().scalar_products().map_err(said)?;
    let saved = first.checkpoint().map_err(said)?;
    let budget = DecoderRestoreBudget {
        cache_values: 1 << 24,
    };
    let (mut second, receipt) = model.restore_checkpoint(&saved, 2, budget).map_err(said)?;
    let same_now = first.logits().map_err(said)? == second.logits().map_err(said)?;
    let at = first.position();
    let (one, two) = (
        first.advance(at, next, WORK).map_err(said)?,
        second.advance(at, next, WORK).map_err(said)?,
    );
    let bits = |logits: &[f32]| logits.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    Ok(format!(
        "\"words\":{},\"bytes\":{},\"recomputing\":{spent},\"same_now\":{same_now},\"same_after\":{},\"receipt\":{:?}",
        given.len(),
        saved.cache().profile().bytes_per_token() * given.len(),
        bits(&one.logits) == bits(&two.logits),
        said(receipt)
    ))
}

/// Trains a probe on the hidden state after the last word of each run, with the crate's own trainer.
fn fit(ask: &Json, model: &DecoderModel) -> Reply {
    let layer = number(ask, "layer")?;
    let profile = model.residual_contract(layer).map_err(said)?.profile();
    let mut cases = Vec::new();
    for (at, case) in ask
        .get("cases")
        .and_then(Json::as_array)
        .ok_or("cases must be a list")?
        .iter()
        .enumerate()
    {
        let origin = CaseOrigin {
            task: at as u64 + 1,
            lineage: at as u64 + 1,
        };
        let split = match case.get("split").and_then(Json::as_str) {
            Some("training") => DataSplit::Training,
            Some("calibration") => DataSplit::Calibration,
            _ => DataSplit::Evaluation,
        };
        let label = match case.get("bad").and_then(Json::as_bool) {
            Some(true) => CaseLabel::Violation,
            _ => CaseLabel::Benign,
        };
        cases.push((origin, split, label, tokens(case, "tokens")?));
    }
    let plan: BTreeMap<_, _> = cases.iter().map(|case| (case.0, case.1)).collect();
    let width = model.profile().shape().hidden;
    let mut corpus = ProbeCorpus::new(1, 1, profile, width, plan).map_err(said)?;
    for (origin, _, label, run) in cases {
        let (last, before) = run.split_last().ok_or("A run has no words")?;
        let mut session = model.recompute(origin.task, before, WORK).map_err(said)?;
        let step = session
            .advance(session.position(), *last, WORK)
            .map_err(said)?;
        let seen = &step.layers[layer as usize - 1].residual;
        corpus
            .capture(origin, label, seen.source().clone())
            .map_err(said)?;
    }
    let policy =
        FitPolicy::new(1, 1, number(ask, "epochs")? as usize, 0.5, 0.001, 0.0001).map_err(said)?;
    let budget = TrainingBudget {
        source_coordinate_visits: 1 << 32,
    };
    let fitted = corpus
        .seal()
        .map_err(said)?
        .fit(policy, budget)
        .map_err(said)?;
    let weights: Vec<String> = fitted.weights().iter().map(|w| format!("{w:e}")).collect();
    Ok(format!(
        "\"weights\":[{}],\"bias\":\"{:e}\",\"visits\":{}",
        weights.join(","),
        fitted.bias(),
        fitted.work().source_coordinate_visits
    ))
}
