use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
const LAYERS: u64 = 2;
const HEADS: usize = 2;
const CHANNELS: usize = 3;
const TOKENS: usize = 6;

/// A new folder with files as an exporter outside this project writes them, byte by byte.
struct Place(PathBuf);

impl Place {
    fn new(texts: u64) -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("fa-model-states-{}-{number}", std::process::id());
        let place = Self(std::env::temp_dir().join(name));
        fs::create_dir(&place.0).unwrap();
        for stream in 1..=texts {
            let bytes = file(stream, LAYERS);
            fs::write(place.0.join(format!("{stream}.states")), bytes).unwrap();
        }
        place.manifest(&manifest(2, texts));
        place
    }

    fn manifest(&self, text: &str) {
        fs::write(self.0.join("manifest.json"), text).unwrap();
    }

    fn ask(&self, words: &[&str]) -> (io::Result<()>, Vec<Json>) {
        let mut args: Vec<OsString> = vec![words[0].into(), self.0.join("manifest.json").into()];
        args.extend(words[1..].iter().map(OsString::from));
        let mut output = Vec::new();
        let result = run(&args, &mut output);
        let lines = String::from_utf8(output).unwrap();
        let lines = lines
            .lines()
            .map(|line| strict_json::parse(line.as_bytes(), Limits::default()).unwrap());
        (result, lines.collect())
    }

    fn copy(&self, asked: &str) -> (io::Result<()>, Vec<Json>, PathBuf) {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = self.0.join(format!("copy-{number}"));
        let (result, lines) = self.ask(&["copy", asked, folder.to_str().unwrap()]);
        (result, lines, folder)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One number of one state. All states of a head lie on a line, apart from a small third part.
fn value(stream: u64, layer: u64, values: bool, token: usize, index: usize) -> f32 {
    // No two states are equal, neither in one text nor in two.
    let along = (stream * 7 % 5) as f32 + stream as f32 * 0.1 + token as f32 * 0.5 - 3.0;
    let place = (layer * 2 + u64::from(values)) as f32;
    match index % CHANNELS {
        0 => along * place,
        1 => -2.0 * along,
        _ => [0.02, -0.02][token % 2],
    }
}

fn header(stream: u64, layer: u64, tokens: usize) -> Vec<u8> {
    let mut bytes = b"FAKVIMG\x01".to_vec();
    bytes.extend((tokens as u32).to_be_bytes());
    // Batch, text, first position, first number in the sequence, number of pieces.
    for word in [0, stream, 0, 1, 1] {
        bytes.extend(u64::to_be_bytes(word));
    }
    for tap in [2 * layer - 1, 2 * layer] {
        for word in [1, 2, 3, tap, 1] {
            bytes.extend(u64::to_be_bytes(word));
        }
        // 32-bit numbers, little end first.
        bytes.extend([0, 0]);
        bytes.extend((HEADS as u32).to_be_bytes());
        bytes.extend((CHANNELS as u32).to_be_bytes());
    }
    bytes.extend((2 * HEADS as u32).to_be_bytes());
    bytes
}

fn file(stream: u64, layers: u64) -> Vec<u8> {
    let mut bytes = b"FAMKVIM\x01".to_vec();
    for word in [1, 1] {
        bytes.extend(u64::to_be_bytes(word));
    }
    bytes.extend((layers as u32).to_be_bytes());
    for layer in 1..=layers {
        bytes.extend(layer.to_be_bytes());
        bytes.extend(header(stream, layer, TOKENS));
    }
    for layer in 1..=layers {
        for token in 0..TOKENS {
            for values in [false, true] {
                for index in 0..HEADS * CHANNELS {
                    bytes.extend(value(stream, layer, values, token, index).to_le_bytes());
                }
            }
        }
    }
    bytes
}

/// The first `fit` texts are there to find directions, and the rest is measured.
fn manifest(fit: u64, texts: u64) -> String {
    let list = |streams: std::ops::RangeInclusive<u64>| {
        let text = |stream| {
            format!(r#"{{"file":"{stream}.states","stream":{stream},"tokens":[5,1,4,2,3,0]}}"#)
        };
        streams.map(text).collect::<Vec<_>>().join(",")
    };
    format!(
        r#"{{"schema":"fa.model-states/1","model":{{"tenant":1,"model":2,"model_generation":3,"layers":{LAYERS},"query_heads":4,"heads":{HEADS},"channels":{CHANNELS}}},"fit":[{}],"measured":[{}]}}"#,
        list(1..=fit),
        list(fit + 1..=texts)
    )
}

fn float(json: &Json) -> f64 {
    let Json::Number(number) = json else {
        panic!("{json:?} is no number");
    };
    number.lexeme().parse().unwrap()
}

#[test]
fn the_dimensions_come_from_files_that_another_program_wrote() {
    let place = Place::new(7);
    let (result, lines) = place.ask(&["dimensions"]);
    result.unwrap();
    assert_eq!(lines.len(), 1 + 2 * 2 * HEADS + 1);
    assert_eq!(lines[0].get("texts").and_then(Json::as_u64), Some(5));
    assert_eq!(lines[0].get("rows").and_then(Json::as_u64), Some(30));
    for line in &lines[1..=2 * 2 * HEADS] {
        let spread = |copy: &str| {
            let said = line.get(copy).and_then(|said| said.get("spread"));
            float(said.and_then(|said| said.get("value")).unwrap())
        };
        assert!(spread("measured") < 1.01, "one line: {line:?}");
        assert!(spread("shuffled") > 1.1, "{line:?}");
    }
}

#[test]
fn an_exact_copy_gives_back_every_number_and_a_smaller_one_says_what_it_lost() {
    let place = Place::new(7);
    let (result, lines, folder) = place.copy("exact");
    result.unwrap();
    assert_eq!(lines.len(), 5 + 4 + 1);
    for stream in 3..=7 {
        let mut expected = Vec::new();
        for layer in 1..=LAYERS {
            for values in [false, true] {
                for token in 0..TOKENS {
                    for index in 0..HEADS * CHANNELS {
                        expected.extend(value(stream, layer, values, token, index).to_le_bytes());
                    }
                }
            }
        }
        assert_eq!(
            fs::read(folder.join(format!("{stream}.f32"))).unwrap(),
            expected
        );
    }
    // The texts that directions may be taken from are not copied.
    assert!(!folder.join("1.f32").exists());

    for (asked, bits, least, most) in [
        ("exact", 32.0, 1.0, 1.0),
        ("leading:0", 9.0, 0.5, 0.999),
        ("whole", 8.0 + 32.0 / 3.0, 0.999, 0.999_999),
        ("learned:1", 32.0 / 3.0, 0.999, 0.999_999),
        ("learned:2", 64.0 / 3.0, 0.999_999, 1.0),
    ] {
        let (result, lines, _) = place.copy(asked);
        result.unwrap();
        let kept: Vec<_> = lines
            .iter()
            .filter(|line| line.get("kind").and_then(Json::as_str) == Some("kept"))
            .collect();
        assert_eq!(kept.len(), 4);
        for line in kept {
            assert!((float(line.get("bits_per_value").unwrap()) - bits).abs() < 0.001);
            for spread in line.get("spread_kept").and_then(Json::as_array).unwrap() {
                let spread = float(spread);
                assert!((least..=most).contains(&spread), "{asked}: {line:?}");
            }
        }
    }
}

#[test]
fn states_from_another_layer_text_or_model_are_refused() {
    let place = Place::new(5);
    let name = place.0.join("4.states");
    let good = fs::read(&name).unwrap();
    let layer = MODEL_DESCRIPTOR_HEADER_BYTES + 8;
    // Inside the description of the first layer: the text, and the tap of the keys.
    let (stream, tap) = (layer + 8 + 4 + 8, layer + 8 + 4 + 40 + 24);
    for (place_in_file, before, after, reason) in [
        (stream + 7, 4, 3, "numerical refusal"),
        (tap + 7, 1, 7, "layer 1 is from elsewhere"),
        (tap - 1, 3, 4, "numerical refusal"),
    ] {
        let mut bytes = good.clone();
        assert_eq!(bytes[place_in_file], before);
        bytes[place_in_file] = after;
        fs::write(&name, &bytes).unwrap();
        let (result, lines) = place.ask(&["dimensions"]);
        let said = result.unwrap_err().to_string();
        assert!(said.contains(reason), "{said}");
        assert!(lines.is_empty());
    }
    let longer: Vec<u8> = good.iter().copied().chain([0]).collect();
    for (bytes, reason) in [
        (file(3, LAYERS), "layer 1 is from another text"),
        (good[..200].to_vec(), "ends too early"),
        (file(4, 1), "numerical refusal"),
        (file(4, 3), "numerical refusal"),
        (good[..good.len() - 1].to_vec(), "numerical refusal"),
        (longer, "numerical refusal"),
    ] {
        fs::write(&name, &bytes).unwrap();
        let said = place.ask(&["dimensions"]).0.unwrap_err().to_string();
        assert!(said.contains(reason), "{said}");
    }
    let other = manifest(2, 5).replace("[5,1,4,2,3,0]", "[5,1,4,2,3]");
    fs::write(&name, &good).unwrap();
    place.manifest(&other);
    let said = place.ask(&["dimensions"]).0.unwrap_err().to_string();
    assert!(said.contains("another text or length"), "{said}");
    place.manifest(&manifest(2, 5));
    place.ask(&["dimensions"]).0.unwrap();
}

#[test]
fn the_manifest_says_everything_exactly_and_no_copy_is_overwritten() {
    let place = Place::new(5);
    let good = manifest(2, 5);
    for (before, after, reason) in [
        (
            "\"fit\"",
            "\"note\":1,\"fit\"",
            "the manifest holds exactly",
        ),
        ("states/1", "states/2", "the schema is"),
        ("\"tenant\":1", "\"tenant\":0", "tenant is a whole number"),
        ("4.states", "../4.states", "file is a plain name"),
        ("4.states", ".states", "file is a plain name"),
        ("\"stream\":4", "\"stream\":5", "the same stream"),
        ("[5,1,4,2,3,0]", "[]", "no list of its tokens"),
        (
            "[5,1,4,2,3,0]",
            "[5,1,4,2,3,\"a\"]",
            "no list of its tokens",
        ),
        (
            "\"measured\":[",
            "\"measured\":{},\"more\":[",
            "the manifest holds exactly",
        ),
        ("\"layers\":2", "\"layers\":129", "too many layers"),
        ("4.states", "9.states", ""),
    ] {
        assert!(good.contains(before), "{before}");
        place.manifest(&good.replacen(before, after, 1));
        let said = place.ask(&["dimensions"]).0.unwrap_err().to_string();
        assert!(said.contains(reason), "{said}");
    }
    place.manifest(&good);
    for asked in [
        "exact:1",
        "leading",
        "leading:24",
        "whole:8",
        "learned:0",
        "learned:4",
        "all",
    ] {
        let (result, lines, folder) = place.copy(asked);
        assert!(
            result.is_err() && lines.is_empty() && !folder.exists(),
            "{asked}"
        );
    }
    let (result, _, folder) = place.copy("leading:23");
    result.unwrap();
    let before = fs::read(folder.join("3.f32")).unwrap();
    let again = ["copy", "leading:0", folder.to_str().unwrap()];
    assert!(place.ask(&again).0.is_err());
    assert_eq!(fs::read(folder.join("3.f32")).unwrap(), before);

    // A learned copy has nothing to learn from.
    place.manifest(&manifest(0, 5));
    assert!(place.copy("learned:1").0.is_err());
    place.copy("whole").0.unwrap();
}
