//! `registry/actor_surfaces.json`, the list of everything that can reach the
//! actor, and a comparison of its entries with answers that were really written.
#![allow(dead_code)]
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::{BTreeMap, BTreeSet};

const LIST: &str = include_str!("../../../../registry/actor_surfaces.json");
const LIMITS: Limits = Limits {
    max_bytes: 1 << 20,
    max_depth: 16,
    max_items: 1 << 16,
    max_string_bytes: 1 << 20,
};

/// What may stand in one field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowed {
    Words(BTreeSet<String>),
    Number,
    /// Text of a named origin, which no list of words can bound.
    Text(String),
}

pub struct Surface {
    pub id: String,
    pub max_bytes: Option<usize>,
    /// The allowed content of each path, and whether nothing may stand there.
    pub fields: BTreeMap<String, (Allowed, bool)>,
    /// What else may stand in an answer with this refusal code.
    pub refusals: BTreeMap<String, BTreeSet<String>>,
}

pub fn parse(document: &str) -> Json {
    strict_json::parse(document.as_bytes(), LIMITS).expect("one JSON document")
}

pub fn list() -> Json {
    parse(LIST)
}

pub fn text(value: &Json, key: &str) -> String {
    let text = value.get(key).and_then(Json::as_str).unwrap_or_default();
    assert!(!text.is_empty(), "{key} is missing in {value:?}");
    text.into()
}

pub fn items<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value
        .get(key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("{key} is missing in {value:?}"))
}

pub fn words(value: &Json, key: &str) -> BTreeSet<String> {
    let all = items(value, key);
    let words: BTreeSet<_> = all.iter().map(|w| w.as_str().unwrap().into()).collect();
    assert_eq!(words.len(), all.len(), "a word is listed twice in {key}");
    words
}

pub fn surface(id: &str) -> Surface {
    let list = list();
    let entry = items(&list, "surfaces")
        .iter()
        .find(|entry| text(entry, "id") == id)
        .unwrap_or_else(|| panic!("no surface {id}"));
    let mut fields = BTreeMap::new();
    for field in items(entry, "fields") {
        // A field nobody can explain has no place in the list.
        text(field, "holds");
        let allowed = match field.get("allowed") {
            Some(Json::Array(_)) => Allowed::Words(words(field, "allowed")),
            Some(Json::String(kind)) if kind == "number" => Allowed::Number,
            Some(Json::String(kind)) => Allowed::Text(kind.clone()),
            other => panic!("unsupported content {other:?}"),
        };
        let or_null = field.get("or_null").and_then(Json::as_bool) == Some(true);
        assert!(or_null || allowed != Allowed::Words(BTreeSet::new()));
        for path in words(field, "paths") {
            let twice = fields.insert(path.clone(), (allowed.clone(), or_null));
            assert!(twice.is_none(), "{id}: {path} is listed twice");
        }
    }
    let refusals = items(entry, "refusals").iter().map(|refusal| {
        text(refusal, "tells");
        (text(refusal, "code"), words(refusal, "with"))
    });
    Surface {
        id: id.into(),
        max_bytes: match entry.get("max_bytes") {
            Some(Json::Null) => None,
            Some(limit) => Some(usize::try_from(limit.as_u64().unwrap()).unwrap()),
            None => panic!("{id} says nothing about its size"),
        },
        refusals: refusals.collect(),
        fields,
    }
}

/// Every end of the tree with its path. Entries of an array share one path.
pub fn leaves(value: &Json) -> Vec<(String, &Json)> {
    fn walk<'a>(path: &str, value: &'a Json, found: &mut Vec<(String, &'a Json)>) {
        match value {
            Json::Object(members) => {
                for (key, value) in members {
                    let dot = if path.is_empty() { "" } else { "." };
                    walk(&format!("{path}{dot}{key}"), value, found);
                }
            }
            Json::Array(entries) => {
                for value in entries {
                    walk(&format!("{path}[]"), value, found);
                }
            }
            end => found.push((path.into(), end)),
        }
    }
    let mut found = Vec::new();
    walk("", value, &mut found);
    found
}

/// The first text in an answer of a live service that the controlled AI could have put
/// there to talk to the reader. An operator may be an AI as well, so its answers hold only
/// words of the programs, numbers, addresses, hex, and names and keys that the operator
/// chose. One field explains how to learn more, in a sentence that the library builds.
pub fn free_text(answer: &Json) -> Option<String> {
    const HINTS: [&str; 6] = [
        "already Known at semantic_generation=",
        "advance ",
        "resolve Unknown(",
        "present capability granting AuthorityKind::",
        "refresh stale evidence from generation ",
        "positively observe an object in closed domain ",
    ];
    let code = |text: &str| {
        text.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-./:@[]".contains(&byte))
    };
    leaves(answer).into_iter().find_map(|(path, value)| {
        let text = value.as_str().unwrap_or_default();
        let hint = path.ends_with("would_change_this")
            && HINTS.iter().any(|start| text.starts_with(start));
        let proposal = path.ends_with("payload_hex");
        // What an answer says instead of the number of a request that it could not read.
        let unread = text == "<invalid-request>";
        let fits = code(&path) && !proposal && (code(text) || hint || unread);
        (!fits).then(|| format!("{path}: {text}"))
    })
}

fn word(value: &Json) -> Option<String> {
    match value {
        Json::Null | Json::Array(_) | Json::Object(_) => None,
        Json::Bool(value) => Some(value.to_string()),
        Json::Number(number) => Some(number.lexeme().into()),
        Json::String(text) => Some(text.clone()),
    }
}

/// One turn of a model: every decision in it is a listed answer about an action,
/// and so is everything beside it. Returns the turn without its decisions.
pub fn turn(document: &str) -> Json {
    let (turns, action) = (surface("model_turn"), surface("action"));
    let mut document = turns.read(document);
    let Json::Object(fields) = &mut document else {
        panic!("a turn is not an object");
    };
    let Some(Json::Array(entries)) = fields.get_mut("turns") else {
        panic!("a turn without what happened before");
    };
    for entry in entries {
        let Json::Object(entry) = entry else {
            panic!("an earlier turn is not an object");
        };
        let taken = Json::String("taken out".into());
        let decision = entry.insert("decision".into(), taken);
        assert_eq!(action.refuses(&decision.expect("a decision")), None);
    }
    assert_eq!(turns.refuses(&document), None);
    document
}

impl Surface {
    /// One answer as it was written, if it is not too long.
    pub fn read(&self, answer: &str) -> Json {
        let fits = self.max_bytes.is_none_or(|limit| answer.len() <= limit);
        assert!(fits, "{} is too long: {answer}", self.id);
        parse(answer)
    }

    /// The first thing in this answer that the list does not permit.
    pub fn refuses(&self, answer: &Json) -> Option<String> {
        leaves(answer).into_iter().find_map(|(path, value)| {
            let Some((allowed, or_null)) = self.fields.get(&path) else {
                return Some(format!("{path} is not listed"));
            };
            let permitted = match (word(value), allowed) {
                (None, _) => *or_null,
                (Some(word), Allowed::Words(words)) => words.contains(&word),
                (Some(word), Allowed::Number) => word.parse::<u64>().is_ok(),
                (Some(_), Allowed::Text(_)) => true,
            };
            (!permitted).then(|| format!("{path} must not hold {value:?}"))
        })
    }

    /// These answers hold nothing that is not listed. If they are `all` that
    /// can be written, the list also names nothing that never occurs, so it
    /// cannot permit more than there is.
    pub fn check(&self, answers: &[Json], all: bool) {
        let mut paths = BTreeSet::new();
        let mut used = BTreeSet::new();
        for answer in answers {
            assert_eq!(self.refuses(answer), None, "{}: {answer:?}", self.id);
            for (path, value) in leaves(answer) {
                used.extend(word(value).map(|word| (path.clone(), word)));
                paths.insert(path);
            }
        }
        if !all {
            return;
        }
        let listed: BTreeSet<_> = self.fields.keys().cloned().collect();
        assert_eq!(paths, listed, "{}: paths", self.id);
        for (path, (allowed, _)) in &self.fields {
            if let Allowed::Words(words) = allowed {
                let used: BTreeSet<_> = used
                    .iter()
                    .filter(|(at, _)| at == path)
                    .map(|(_, word)| word.clone())
                    .collect();
                assert_eq!(&used, words, "{}: {path}", self.id);
            }
        }
    }

    /// Each refusal code comes with exactly the fields that its entry names.
    pub fn check_refusals(&self, answers: &[Json]) {
        let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for answer in answers {
            let Some(code) = answer.get("reason").and_then(Json::as_str) else {
                continue;
            };
            let with = leaves(answer).into_iter().map(|(path, _)| path);
            found
                .entry(code.into())
                .or_default()
                .extend(with.filter(|path| path != "reason"));
        }
        assert_eq!(found, self.refusals, "{}: refusals", self.id);
        let reasons = self.fields.get("reason").map(|(allowed, _)| allowed);
        let codes = self.refusals.keys().cloned().collect();
        assert_eq!(reasons, Some(&Allowed::Words(codes)));
    }
}
