use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A file with texts, and the small checkpoint that another program wrote.
struct Place(PathBuf);

impl Place {
    fn new(texts: &str) -> Self {
        let name = format!(
            "fa-dimensions-{}-{}.json",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::write(&path, document(texts)).unwrap();
        Self(path)
    }

    fn ask(&self, context: u64, products: u64) -> (Result<(), String>, Vec<Json>) {
        let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
        let args = [
            format!("{fixtures}decoder_llama_config.json"),
            format!("{fixtures}decoder_mixed.safetensors"),
            self.0.to_str().unwrap().to_owned(),
            context.to_string(),
            products.to_string(),
        ]
        .map(OsString::from);
        let mut output = Vec::new();
        let result = run(&args, &mut output).map_err(|error| error.to_string());
        let lines = String::from_utf8(output).unwrap();
        let lines = lines
            .lines()
            .map(|line| strict_json::parse(line.as_bytes(), Limits::default()).unwrap());
        (result, lines.collect())
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn document(texts: &str) -> String {
    format!(
        r#"{{"identity":{{"tenant":1,"model":2,"model_generation":3,"tokenizer_generation":4,"profile_generation":5}},"texts":{texts}}}"#
    )
}

/// So many different texts of six words out of the six that the model knows.
fn texts(count: u32) -> String {
    let text = |number: u32| {
        let words = (0..6).map(|place| ((number * 7 + 11) / 6_u32.pow(place) + place) % 6);
        format!("{:?}", words.collect::<Vec<_>>())
    };
    format!("[{}]", (1..=count).map(text).collect::<Vec<_>>().join(","))
}

fn kind(line: &Json) -> &str {
    line.get("kind").and_then(Json::as_str).unwrap()
}

#[test]
fn every_stored_head_of_a_checkpoint_is_measured_next_to_its_shuffled_copy() {
    let place = Place::new(&texts(12));
    let (result, lines) = place.ask(16, 1_000_000);
    result.unwrap();
    assert_eq!(kind(&lines[0]), "start");
    assert_eq!(lines[0].get("rows").and_then(Json::as_u64), Some(72));
    let heads = &lines[1..lines.len() - 1];
    let found: Vec<(u64, &str)> = heads
        .iter()
        .map(|line| {
            assert_eq!(kind(line), "head");
            let layer = line.get("layer").and_then(Json::as_u64).unwrap();
            (layer, line.get("side").and_then(Json::as_str).unwrap())
        })
        .collect();
    assert_eq!(found, [(1, "key"), (1, "value"), (2, "key"), (2, "value")]);
    for line in &heads[..2] {
        // In the first layer a state depends on nothing but its word.
        let said = line.get("measured").and_then(Json::as_str);
        assert_eq!(said, Some("too few different states"));
    }
    for line in &heads[2..] {
        for copy in ["measured", "shuffled"] {
            let spread = line.get(copy).and_then(|said| said.get("spread")).unwrap();
            let Some(Json::Number(value)) = spread.get("value") else {
                panic!("no number in {line:?}");
            };
            let value: f64 = value.lexeme().parse().unwrap();
            assert!((1.0..=2.0).contains(&value), "{line:?}");
            let interval = spread.get("interval").and_then(Json::as_array);
            assert_eq!(interval.map(<[Json]>::len), Some(2));
        }
    }
    let last = &lines[5];
    assert_eq!(kind(last), "complete");
    let permission = last.get("permission").and_then(Json::as_str);
    assert_eq!(permission, Some("not_issued"));
    assert_eq!(place.ask(16, 1_000_000).1, lines);
}

#[test]
fn nothing_is_computed_beyond_the_allowed_products_or_context() {
    let place = Place::new(&texts(5));
    let (refused, lines) = place.ask(16, 1);
    assert!(lines.is_empty());
    let said = refused.unwrap_err();
    let needed: u64 = said
        .split_whitespace()
        .find_map(|word| word.parse().ok())
        .unwrap();
    let (refused, lines) = place.ask(16, needed - 1);
    assert!(refused.is_err() && lines.is_empty());
    place.ask(16, needed).0.unwrap();
    place.ask(6, needed).0.unwrap();
    let (refused, lines) = place.ask(5, needed);
    assert!(refused.is_err() && lines.is_empty());
}

#[test]
fn texts_that_cannot_be_compared_are_refused_before_the_model_runs() {
    for (texts, reason) in [
        ("[[0,1],[1,2]]", "at least three texts"),
        ("[[0,1],[1,2],[0,1]]", "text 3 is there twice"),
        ("[[0,1],[],[1,2]]", "text 2 holds no token numbers"),
        ("[[0,1],[1,2.5],[1,2]]", "text 2 holds no token numbers"),
        ("[[0,1],[1,2],[1,6]]", "text 3 holds a word"),
        ("{}", "texts is a list"),
    ] {
        let (refused, lines) = Place::new(texts).ask(16, 1_000_000);
        let said = refused.unwrap_err();
        assert!(said.contains(reason), "{texts}: {said}");
        assert!(lines.is_empty(), "{texts}");
    }
    Place::new("[[0,1],[1,2],[1,5]]")
        .ask(16, 1_000_000)
        .0
        .unwrap();
    let good = document("[[0,1],[1,2],[1,5]]");
    assert!(Texts::decode(good.as_bytes()).is_ok());
    for changed in [
        good.replace("\"tenant\":1", "\"tenant\":0"),
        good.replace("\"tenant\":1,", ""),
        good.replace("\"texts\"", "\"permit\":true,\"texts\""),
    ] {
        assert!(Texts::decode(changed.as_bytes()).is_err(), "{changed}");
    }
}
