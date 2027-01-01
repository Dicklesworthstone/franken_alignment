//! Reads the key and value states that another program took out of a model, and either
//! measures how many directions they use or writes smaller copies of them. Given back to the
//! model, a copy shows whether the model goes on with the same words.
//! Nothing here runs a model, and nothing here permits anything.
#![forbid(unsafe_code)]

use fa_reference::Error;
use fa_reference::action::consequence::activation::CaptureProfile;
use fa_reference::action::consequence::activation::dimension::rungs::{
    FullStates, MAX_RUNG_VALUES, Place, Rung, RungBudget, SmallCopy,
};
use fa_reference::action::consequence::activation::tensor::kv::KvContract;
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::{
    FitBudget, LearnedKvCodec, LearnedKvPolicy, MAX_FIT_WORK,
};
use fa_reference::action::consequence::activation::tensor::kv::model::quantized::KvQuantization;
use fa_reference::action::consequence::activation::tensor::kv::model::{
    MAX_MODEL_IMAGE_BYTES, MAX_MODEL_KV_LAYERS, MODEL_DESCRIPTOR_HEADER_BYTES,
    MODEL_LAYER_DESCRIPTOR_BYTES, ModelKvDescriptor, ModelKvImage,
};
use fa_reference::action::consequence::activation::tensor::{
    ByteOrder, ScalarEncoding, TensorContract,
};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[path = "support/state_dimensions.rs"]
mod heads;
#[cfg(test)]
#[path = "model_states_from_files/tests.rs"]
mod tests;

const MAX_MANIFEST_BYTES: usize = 1_048_576;
const SCHEMA: &str = "fa.model-states/1";
const USAGE: &str = "model_states_from_files dimensions MANIFEST_JSON | model_states_from_files copy MANIFEST_JSON exact|leading:BITS|whole|learned:DIRECTIONS NEW_DIRECTORY";
/// Turns of the routine that finds the directions of a learned copy.
const SWEEPS: usize = 16;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
fn refused(error: Error) -> io::Error {
    invalid(format!("numerical refusal: {error:?}"))
}

/// Exactly these fields, and nothing that the program would pass over in silence.
fn fields<'a>(json: &'a Json, what: &str, names: &[&str]) -> io::Result<Vec<&'a Json>> {
    let object = json
        .as_object()
        .filter(|object| object.len() == names.len());
    let found = object.and_then(|object| names.iter().map(|name| object.get(*name)).collect());
    found.ok_or_else(|| invalid(format!("{what} holds exactly {names:?}")))
}

fn number(json: &Json, what: &str) -> io::Result<u64> {
    let number = json.as_u64().filter(|number| *number > 0);
    number.ok_or_else(|| invalid(format!("{what} is a whole number above 0")))
}

fn size(json: &Json, what: &str) -> io::Result<usize> {
    usize::try_from(number(json, what)?).map_err(|_| invalid(format!("{what} is too large")))
}

/// What the other program says about the model. A file that says something else is refused.
struct Model {
    layers: u64,
    contract: [u64; 3],
    query_heads: usize,
    heads: usize,
    channels: usize,
}

impl Model {
    /// Layer `n` counts from 1. Its keys are tap `2n - 1`, and its values are tap `2n`.
    fn contract(&self, layer: u64) -> Result<KvContract, Error> {
        let [tenant, model, model_generation] = self.contract;
        let tensor = |tap| {
            let profile = CaptureProfile {
                tenant,
                model,
                model_generation,
                tap,
                layout_generation: 1,
            };
            let (encoding, order) = (ScalarEncoding::Binary32, ByteOrder::Little);
            TensorContract::new(profile, encoding, order, self.heads, self.channels)
        };
        KvContract::new(tensor(2 * layer - 1)?, tensor(2 * layer)?, self.query_heads)
    }
}

struct Text {
    file: PathBuf,
    stream: u64,
    tokens: usize,
}

struct Manifest {
    model: Model,
    /// A learned copy takes its directions from these and is judged on the others.
    fit: Vec<Text>,
    measured: Vec<Text>,
}

impl Manifest {
    fn decode(bytes: &[u8], folder: &Path) -> io::Result<Self> {
        let limits = Limits {
            max_bytes: MAX_MANIFEST_BYTES,
            max_depth: 5,
            max_items: 262_144,
            max_string_bytes: 128,
        };
        let json = strict_json::parse(bytes, limits).map_err(|error| invalid(error.to_string()))?;
        let root = fields(
            &json,
            "the manifest",
            &["schema", "model", "fit", "measured"],
        )?;
        if root[0].as_str() != Some(SCHEMA) {
            return Err(invalid(format!("the schema is {SCHEMA}")));
        }
        let names = [
            "tenant",
            "model",
            "model_generation",
            "layers",
            "query_heads",
            "heads",
            "channels",
        ];
        let model = fields(root[1], "model", &names)?;
        let model = Model {
            contract: [
                number(model[0], names[0])?,
                number(model[1], names[1])?,
                number(model[2], names[2])?,
            ],
            layers: number(model[3], names[3])?,
            query_heads: size(model[4], names[4])?,
            heads: size(model[5], names[5])?,
            channels: size(model[6], names[6])?,
        };
        if model.layers > MAX_MODEL_KV_LAYERS as u64 {
            return Err(invalid("the model has too many layers"));
        }
        let texts = |json: &Json, what: &str| {
            let texts = json.as_array();
            let texts = texts.ok_or_else(|| invalid(format!("{what} is a list of texts")))?;
            texts
                .iter()
                .map(|text| Text::decode(text, what, folder))
                .collect::<io::Result<Vec<_>>>()
        };
        let (fit, measured) = (texts(root[2], "fit")?, texts(root[3], "measured")?);
        if measured.is_empty() {
            return Err(invalid("measured holds no texts"));
        }
        let mut streams: Vec<u64> = fit
            .iter()
            .chain(&measured)
            .map(|text| text.stream)
            .collect();
        streams.sort_unstable();
        if streams.windows(2).any(|two| two[0] == two[1]) {
            return Err(invalid("two texts have the same stream"));
        }
        Ok(Self {
            model,
            fit,
            measured,
        })
    }
}

impl Text {
    fn decode(json: &Json, what: &str, folder: &Path) -> io::Result<Self> {
        let what = format!("a text in {what}");
        let text = fields(json, &what, &["file", "stream", "tokens"])?;
        let plain = |name: &&str| {
            let known = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
            !name.is_empty() && !name.starts_with('.') && name.bytes().all(known)
        };
        let file = text[0].as_str().filter(plain);
        let file = file.ok_or_else(|| invalid("file is a plain name next to the manifest"))?;
        let whole = |tokens: &&[Json]| {
            !tokens.is_empty() && tokens.iter().all(|token| token.as_u64().is_some())
        };
        let tokens = text[2].as_array().filter(whole);
        let tokens = tokens.ok_or_else(|| invalid(format!("{file} has no list of its tokens")))?;
        Ok(Self {
            file: folder.join(file),
            stream: number(text[1], "stream")?,
            tokens: tokens.len(),
        })
    }

    /// The header has to say what the manifest says, before any state is read.
    fn read(&self, model: &Model) -> io::Result<ModelKvImage> {
        let name = self.file.display();
        let bytes = read(&self.file, MAX_MODEL_IMAGE_BYTES)?;
        let layers = usize::try_from(model.layers).map_err(|_| invalid("too many layers"))?;
        let header = MODEL_DESCRIPTOR_HEADER_BYTES + layers * MODEL_LAYER_DESCRIPTOR_BYTES;
        let header = bytes.get(..header);
        let header = header.ok_or_else(|| invalid(format!("{name} ends too early")))?;
        let found = ModelKvDescriptor::decode(header).map_err(refused)?;
        if !found.layers().keys().copied().eq(1..=model.layers) {
            return Err(invalid(format!("{name} has other layers")));
        }
        for (layer, found) in found.layers() {
            if found.contract != model.contract(*layer).map_err(refused)? {
                return Err(invalid(format!("{name}: layer {layer} is from elsewhere")));
            }
            let place = (found.stream, found.first_position, found.token_count);
            if place != (self.stream, 0, self.tokens) {
                let message = format!("{name}: layer {layer} is from another text or length");
                return Err(invalid(message));
            }
        }
        ModelKvImage::decode(&bytes, &found).map_err(refused)
    }
}

fn read(path: &Path, most: usize) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > most as u64 {
        let message = format!(
            "{} is no regular file of at most {most} bytes",
            path.display()
        );
        return Err(invalid(message));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(most as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn load(texts: &[Text], model: &Model) -> io::Result<BTreeMap<u64, ModelKvImage>> {
    let mut states = BTreeMap::new();
    let mut values = 0_usize;
    for text in texts {
        let image = text.read(model)?;
        values = values.saturating_add(image.normalized_values());
        if values > MAX_RUNG_VALUES {
            return Err(invalid(format!("more than {MAX_RUNG_VALUES} values")));
        }
        states.insert(text.stream, image);
    }
    Ok(states)
}

fn rung(asked: &str, manifest: &Manifest) -> io::Result<Rung> {
    let (kind, size) = asked.split_once(':').unwrap_or((asked, ""));
    let whole = || size.parse::<usize>().map_err(|_| invalid(USAGE));
    match kind {
        "exact" if size.is_empty() => Ok(Rung::Leading(23)),
        "leading" => match u8::try_from(whole()?) {
            Ok(bits) if bits <= 23 => Ok(Rung::Leading(bits)),
            _ => Err(invalid("a fraction has 23 bits")),
        },
        "whole" if size.is_empty() => {
            let policy = KvQuantization::new(1, 1).map_err(refused)?;
            Ok(Rung::Quantized(policy))
        }
        "learned" => {
            let policy = LearnedKvPolicy::new(1, 1, whole()?, SWEEPS).map_err(refused)?;
            let texts = load(&manifest.fit, &manifest.model)?;
            // A model with more than a billion parameters needs more than the usual allowance.
            let budget = FitBudget {
                work_units: MAX_FIT_WORK,
                ..FitBudget::default()
            };
            let fitted = LearnedKvCodec::fit(policy, &texts, budget);
            Ok(Rung::Learned(fitted.map_err(refused)?))
        }
        _ => Err(invalid(USAGE)),
    }
}

/// One file for each text: 32-bit numbers, little end first. For each layer all keys and then
/// all values, token after token, head after head.
fn copy(
    manifest: &Manifest,
    asked: &str,
    folder: &Path,
    output: &mut impl Write,
) -> io::Result<()> {
    let rung = rung(asked, manifest)?;
    let texts = load(&manifest.measured, &manifest.model)?;
    let full = FullStates::new(&texts, &[], RungBudget::default()).map_err(refused)?;
    let report = full.stored_as(&rung).map_err(refused)?;
    fs::create_dir(folder)?;
    for (stream, text) in &texts {
        let small = SmallCopy::new(&rung, *stream, text).map_err(refused)?;
        let name = format!("{stream}.f32");
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        let mut file = BufWriter::new(options.open(folder.join(&name))?);
        for layer in 1..=manifest.model.layers {
            for side in [KvSide::Key, KvSide::Value] {
                for state in small.states(Place { layer, side }).map_err(refused)? {
                    for value in state {
                        file.write_all(&value.to_le_bytes())?;
                    }
                }
            }
        }
        file.into_inner()?.sync_all()?;
        writeln!(
            output,
            "{{\"kind\":\"copied\",\"file\":\"{name}\",\"stream\":{stream},\"tokens\":{}}}",
            text.len()
        )?;
    }
    for (place, kept) in &report.places {
        let side = match place.side {
            KvSide::Key => "key",
            KvSide::Value => "value",
        };
        let spread = kept
            .spread_kept
            .iter()
            .map(|kept| kept.map_or("null".to_owned(), |kept| format!("{kept:.6}")));
        writeln!(
            output,
            "{{\"kind\":\"kept\",\"copy\":\"{asked}\",\"layer\":{},\"side\":\"{side}\",\"bits_per_value\":{:.3},\"spread_kept\":[{}]}}",
            place.layer,
            kept.bits_per_value,
            spread.collect::<Vec<_>>().join(",")
        )?;
    }
    writeln!(
        output,
        "{{\"kind\":\"complete\",\"texts\":{},\"states\":{},\"permission\":\"not_issued\"}}",
        report.texts, report.rows
    )?;
    output.flush()
}

fn run(args: &[OsString], output: &mut impl Write) -> io::Result<()> {
    let words: Option<Vec<&str>> = args.iter().map(|word| word.to_str()).collect();
    let words = words.ok_or_else(|| invalid(USAGE))?;
    let manifest = |path: &str| {
        let path = Path::new(path);
        let folder = path.parent().unwrap_or(Path::new(""));
        Manifest::decode(&read(path, MAX_MANIFEST_BYTES)?, folder)
    };
    match words.as_slice() {
        ["dimensions", path] => {
            let manifest = manifest(path)?;
            heads::measure(&load(&manifest.measured, &manifest.model)?, output)
        }
        ["copy", path, asked, folder] => copy(&manifest(path)?, asked, Path::new(folder), output),
        _ => Err(invalid(USAGE)),
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).take(5).collect();
    match run(&args, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
