//! How many directions do the stored states of a model use? The model runs over the given
//! texts, and every stored head is measured next to a shuffled copy of its own states.
//! No tokenizer, download or output file, and nothing here permits anything.
#![forbid(unsafe_code)]

use fa_reference::Error;
use fa_reference::action::consequence::activation::dimension::{
    DimensionBudget, DimensionEstimate, MAX_SAMPLE_ROWS, MAX_SAMPLE_SEQUENCES,
    NEIGHBOUR_ASSUMPTIONS, SPREAD_ASSUMPTIONS, StateSample,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::safetensors::pretrained::CheckpointFileLimits;
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, DecoderIdentity, DecoderModel, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::ModelKvImage;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::GroupKey;
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Debug;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::process::ExitCode;

#[cfg(test)]
#[path = "state_dimensions_from_checkpoint/tests.rs"]
mod tests;

const MAX_TEXTS_BYTES: usize = 262_144;
/// All states stay in memory until the last head was measured. This is half a gibibyte.
const MAX_KEPT_VALUES: usize = 134_217_728;
const SEED: u64 = 1;
const USAGE: &str = "state_dimensions_from_checkpoint CONFIG_JSON WEIGHTS_SAFETENSORS TEXTS_JSON CONTEXT PRODUCT_BUDGET";
const IDENTITY: [&str; 5] = [
    "tenant",
    "model",
    "model_generation",
    "tokenizer_generation",
    "profile_generation",
];

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
fn refused(error: impl Debug) -> io::Error {
    invalid(format!("numerical refusal: {error:?}"))
}

struct Texts {
    identity: DecoderIdentity,
    texts: Vec<Vec<u32>>,
}

impl Texts {
    fn rows(&self) -> usize {
        self.texts.iter().map(Vec::len).sum()
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let limits = Limits {
            max_bytes: MAX_TEXTS_BYTES,
            max_depth: 4,
            max_items: MAX_SAMPLE_ROWS + 2 * MAX_SAMPLE_SEQUENCES + 32,
            max_string_bytes: 64,
        };
        let json = strict_json::parse(bytes, limits).map_err(|error| invalid(error.to_string()))?;
        let root = json
            .as_object()
            .filter(|root| root.len() == 2)
            .ok_or_else(|| invalid("the file holds exactly two fields: identity and texts"))?;
        let identity = root
            .get("identity")
            .and_then(Json::as_object)
            .filter(|identity| identity.len() == IDENTITY.len())
            .ok_or_else(|| invalid(format!("identity holds exactly {IDENTITY:?}")))?;
        let number = |name: &str| {
            identity
                .get(name)
                .and_then(Json::as_u64)
                .filter(|value| *value > 0)
                .ok_or_else(|| invalid(format!("identity.{name} is a number above 0")))
        };
        let identity = DecoderIdentity {
            tenant: number(IDENTITY[0])?,
            model: number(IDENTITY[1])?,
            model_generation: number(IDENTITY[2])?,
            tokenizer_generation: number(IDENTITY[3])?,
            profile_generation: number(IDENTITY[4])?,
        };
        let given = root
            .get("texts")
            .and_then(Json::as_array)
            .ok_or_else(|| invalid("texts is a list of lists of token numbers"))?;
        let mut texts = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, text) in given.iter().enumerate() {
            let text = text
                .as_array()
                .filter(|text| !text.is_empty())
                .and_then(|text| {
                    let token = |value: &Json| u32::try_from(value.as_u64()?).ok();
                    text.iter().map(token).collect::<Option<Vec<u32>>>()
                })
                .ok_or_else(|| invalid(format!("text {} holds no token numbers", index + 1)))?;
            // The interval counts texts. The same text twice would make it too small.
            if !seen.insert(text.clone()) {
                return Err(invalid(format!("text {} is there twice", index + 1)));
            }
            texts.push(text);
        }
        Ok(Self { identity, texts })
    }
}

/// Everything is admitted before the model computes anything.
fn admit(model: &DecoderModel, texts: &Texts, products: u64) -> io::Result<()> {
    let words = model.profile().shape().vocabulary;
    for (index, text) in texts.texts.iter().enumerate() {
        if text.iter().any(|word| *word as usize >= words) {
            return Err(invalid(format!(
                "text {} holds a word that the model does not have; it has {words}",
                index + 1
            )));
        }
    }
    let profile = model.cache_profile();
    for layer in profile.layers().values() {
        for tensor in [layer.keys(), layer.values()] {
            DimensionBudget::default()
                .admit(texts.rows(), texts.texts.len(), tensor.channels())
                .map_err(|error| match error {
                    Error::Incomplete => invalid("at least three texts are needed"),
                    error => refused(error),
                })?;
        }
    }
    if texts.rows().saturating_mul(profile.values_per_token()) > MAX_KEPT_VALUES {
        return Err(invalid(format!(
            "{} tokens with {} values each are more than the {MAX_KEPT_VALUES} values kept in memory",
            texts.rows(),
            profile.values_per_token()
        )));
    }
    let mut needed = 0_u64;
    for text in &texts.texts {
        let work = model.estimate(0, text.len()).map_err(refused)?;
        needed = needed.saturating_add(work.scalar_products().map_err(refused)?);
    }
    if needed > products {
        return Err(invalid(format!(
            "these texts need {needed} products, and {products} are allowed"
        )));
    }
    Ok(())
}

fn number(estimate: DimensionEstimate) -> String {
    let interval = estimate.interval.map_or("null".to_owned(), |[low, high]| {
        format!("[{low:.3},{high:.3}]")
    });
    format!(
        "{{\"value\":{:.3},\"interval\":{interval}}}",
        estimate.value
    )
}

/// If every state has an exact copy in another text, no neighbour says anything.
/// That is an answer about this head, and the others are still measured.
fn said(sample: &StateSample) -> Result<String, Error> {
    match sample.measure(DimensionBudget::default()) {
        Ok(report) => Ok(format!(
            "{{\"spread\":{},\"neighbours\":{},\"repeated_rows\":{}}}",
            number(report.spread),
            number(report.neighbours),
            report.repeated_rows
        )),
        Err(Error::Incomplete) => Ok("\"too few different states\"".to_owned()),
        Err(error) => Err(error),
    }
}

fn measure(
    model: &DecoderModel,
    texts: &Texts,
    products: u64,
    output: &mut impl Write,
) -> io::Result<()> {
    admit(model, texts, products)?;
    writeln!(
        output,
        "{{\"kind\":\"start\",\"schema\":\"fa.state-dimensions/1\",\"texts\":{},\"rows\":{},\"shuffle_seed\":{SEED},\"spread_assumes\":\"{SPREAD_ASSUMPTIONS}\",\"neighbours_assume\":\"{NEIGHBOUR_ASSUMPTIONS}\"}}",
        texts.texts.len(),
        texts.rows()
    )?;
    let budget = DecoderBudget {
        scalar_products: products,
    };
    let mut states: BTreeMap<u64, ModelKvImage> = BTreeMap::new();
    for (index, text) in texts.texts.iter().enumerate() {
        let name = index as u64 + 1;
        let run = model.recompute(name, text, budget).map_err(refused)?;
        states.insert(name, run.cache_image().map_err(refused)?);
    }
    let mut heads = 0;
    for (layer, contract) in model.cache_profile().layers() {
        for (side, name, tensor) in [
            (KvSide::Key, "key", contract.keys()),
            (KvSide::Value, "value", contract.values()),
        ] {
            for head in 0..tensor.heads() {
                let group = GroupKey {
                    layer: *layer,
                    side,
                    head,
                };
                let sample = StateSample::from_cache(&states, group, DimensionBudget::default())
                    .map_err(refused)?;
                let shuffled = sample.shuffled(SEED).map_err(refused)?;
                writeln!(
                    output,
                    "{{\"kind\":\"head\",\"layer\":{layer},\"side\":\"{name}\",\"head\":{head},\"width\":{},\"measured\":{},\"shuffled\":{}}}",
                    tensor.channels(),
                    said(&sample).map_err(refused)?,
                    said(&shuffled).map_err(refused)?
                )?;
                output.flush()?;
                heads += 1;
            }
        }
    }
    writeln!(
        output,
        "{{\"kind\":\"complete\",\"heads\":{heads},\"permission\":\"not_issued\"}}"
    )?;
    output.flush()
}

fn read(path: &OsString) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_TEXTS_BYTES as u64 {
        return Err(invalid(
            "the texts are not in a regular file of at most 256 KiB",
        ));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_TEXTS_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn run(args: &[OsString], output: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let [config, weights, texts, context, products] = args else {
        return Err(invalid(USAGE).into());
    };
    let whole = |text: &OsString| {
        let text = text.to_str()?;
        let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        text.parse::<u64>().ok().filter(|_| digits)
    };
    let context = whole(context).and_then(|context| usize::try_from(context).ok());
    let (Some(context), Some(products)) = (context, whole(products)) else {
        return Err(invalid(USAGE).into());
    };
    if products > MAX_DECODER_PRODUCTS {
        return Err(invalid(format!("at most {MAX_DECODER_PRODUCTS} products")).into());
    }
    let texts = Texts::decode(&read(texts)?)?;
    let (model, _) = DecoderModel::from_llama_files(
        texts.identity,
        context,
        config,
        weights,
        CheckpointFileLimits::default(),
    )?;
    Ok(measure(&model, &texts, products, output)?)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).take(6).collect();
    match run(&args, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
