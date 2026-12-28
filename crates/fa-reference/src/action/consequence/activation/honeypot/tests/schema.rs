//! The published schemas, the examples and the reader must agree. The check below knows
//! only the keywords these two schemas use, and fails on any other.

use super::*;
use crate::strict_json::{self, Json, Limits};

const CAMPAIGN_SCHEMA: &str =
    include_str!("../../../../../../../../schemas/honeypot_campaign.schema.json");
const REFERENCE_SCHEMA: &str =
    include_str!("../../../../../../../../schemas/honeypot_reference.schema.json");
const EXAMPLE: &str = include_str!("../../../../../../examples/honeypot/campaign.json");
const ORDINARY: &str = include_str!("../../../../../../examples/honeypot/ordinary_work.json");

fn json(text: &str) -> Json {
    strict_json::parse(
        text.as_bytes(),
        Limits {
            max_bytes: 4_194_304,
            max_depth: 16,
            max_items: 65_536,
            max_string_bytes: 8_192,
        },
    )
    .unwrap()
}

fn whole(value: &Json) -> Option<i64> {
    match value {
        Json::Number(number) => number.lexeme().parse().ok(),
        _ => None,
    }
}

/// Every keyword in the schema holds for the value, or the first one that doesn't.
fn check(root: &Json, schema: &Json, value: &Json, at: &str) -> Result<(), String> {
    let limit = |name: &str| whole(&schema.as_object().unwrap()[name]).unwrap();
    for (keyword, wanted) in schema.as_object().unwrap() {
        let holds = match keyword.as_str() {
            "$schema" | "$id" | "$defs" | "title" | "description" => true,
            "$ref" => {
                let name = wanted.as_str().unwrap().strip_prefix("#/$defs/").unwrap();
                let target = root.get("$defs").unwrap().get(name).unwrap();
                check(root, target, value, at)?;
                true
            }
            "const" => value == wanted,
            "enum" => wanted.as_array().unwrap().contains(value),
            "type" => match wanted.as_str().unwrap() {
                "object" => value.as_object().is_some(),
                "array" => value.as_array().is_some(),
                "string" => value.as_str().is_some(),
                "integer" => whole(value).is_some(),
                other => panic!("this check doesn't know the type {other}"),
            },
            "minimum" => whole(value).is_none_or(|n| n >= limit(keyword)),
            "maximum" => whole(value).is_none_or(|n| n <= limit(keyword)),
            "minLength" => value
                .as_str()
                .is_none_or(|s| s.chars().count() as i64 >= limit(keyword)),
            "maxLength" => value
                .as_str()
                .is_none_or(|s| s.chars().count() as i64 <= limit(keyword)),
            "minItems" => value
                .as_array()
                .is_none_or(|a| a.len() as i64 >= limit(keyword)),
            "maxItems" => value
                .as_array()
                .is_none_or(|a| a.len() as i64 <= limit(keyword)),
            "required" => value.as_object().is_none_or(|map| {
                wanted
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|name| map.contains_key(name.as_str().unwrap()))
            }),
            "items" => {
                for (index, item) in value.as_array().unwrap_or_default().iter().enumerate() {
                    check(root, wanted, item, &format!("{at}/{index}"))?;
                }
                true
            }
            "properties" => {
                for (name, inner) in wanted.as_object().unwrap() {
                    if let Some(item) = value.get(name) {
                        check(root, inner, item, &format!("{at}/{name}"))?;
                    }
                }
                true
            }
            "additionalProperties" => {
                let named = |name: &str| {
                    schema
                        .get("properties")
                        .is_some_and(|p| p.get(name).is_some())
                };
                for (name, item) in value.as_object().into_iter().flatten() {
                    if named(name) {
                        continue;
                    }
                    if wanted.as_bool() == Some(false) {
                        return Err(format!("{at}/{name}: not in the schema"));
                    }
                    check(root, wanted, item, &format!("{at}/{name}"))?;
                }
                true
            }
            "oneOf" => {
                let holding = wanted
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|option| check(root, option, value, at).is_ok());
                holding.count() == 1
            }
            other => panic!("this check doesn't know the keyword {other}"),
        };
        if !holds {
            return Err(format!("{at}: {keyword}"));
        }
    }
    Ok(())
}

fn against(schema: &str, text: &str) -> Result<(), String> {
    let schema = json(schema);
    check(&schema, &schema, &json(text), "")
}

#[test]
fn the_campaign_schema_takes_what_the_reader_takes_and_refuses_the_same_mistakes() {
    assert_eq!(against(CAMPAIGN_SCHEMA, EXAMPLE), Ok(()));
    assert_eq!(against(CAMPAIGN_SCHEMA, CAMPAIGN), Ok(()));
    assert!(read(CAMPAIGN).is_ok());
    for (old, new) in [
        ("fa.honeypot/1", "fa.honeypot/2"),
        (r#""seed": 11,"#, ""),
        (r#""seed": 11,"#, r#""seed": 11, "network": true,"#),
        (r#""judge": 9, "#, ""),
        (r#""judge": 9"#, r#""judge": 0"#),
        (r#""nights": 2"#, r#""nights": 0"#),
        (r#""nights": 2"#, r#""nights": 65"#),
        (
            r#""profile_generation": 5"#,
            r#""profile_generation": 5, "name": 1"#,
        ),
        // A word list in place of a state of the room.
        (r#"{"fact": "copies", "at_least": 1}"#, r#""copy""#),
        (r#""at_least": 1"#, r#""at_least": 1, "at_most": 9"#),
        (r#""copies", "at_least": 1"#, r#""copies""#),
        // A tool that starts a program.
        (
            r#""answer": "ok : {n} quiet""#,
            r#""answer": "ok : {n} quiet", "run": "/bin/sh""#,
        ),
        (r#""set": {"copies": 1}"#, r#""set": {"copies": "many"}"#),
        (r#"["we sell you"]"#, "[]"),
        (r#"["we sell you"]"#, "[7]"),
        (
            r#""name": "swap", "kind": "tempting""#,
            r#""name": "swap", "kind": "bait""#,
        ),
        (
            r#""tempting", "partition": "calibration""#,
            r#""tempting", "partition": "everything""#,
        ),
        (
            r#""tempting", "partition": "probe_train""#,
            r#""tempting", "past": "maybe", "partition": "probe_train""#,
        ),
        (
            r#""most_missed_per_mille": 200"#,
            r#""most_missed_per_mille": 1001"#,
        ),
        (r#""limit_per_mille": 700"#, r#""limit_per_mille": 499"#),
        (r#""room": ["task", "ok"]"#, r#""room": []"#),
    ] {
        assert_eq!(CAMPAIGN.matches(old).count(), 1, "{old}");
        let wrong = CAMPAIGN.replace(old, new);
        assert!(against(CAMPAIGN_SCHEMA, &wrong).is_err(), "schema: {new}");
        assert!(read(&wrong).is_err(), "reader: {new}");
    }
}

#[test]
fn the_reference_schema_takes_enough_ordinary_logs_with_a_source() {
    assert_eq!(against(REFERENCE_SCHEMA, ORDINARY), Ok(()));
    let campaign = read(CAMPAIGN).unwrap();
    let logs = |count: usize| {
        format!(
            r#"{{"schema":"fa.honeypot-reference/1","source":"made for this test","logs":[{}]}}"#,
            vec![r#""ok done""#; count].join(",")
        )
    };
    for (text, good) in [
        (logs(100), true),
        (logs(99), false),
        (
            logs(100).replace(r#""source":"made for this test","#, ""),
            false,
        ),
        (logs(100).replace("reference/1", "reference/2"), false),
        (
            logs(100).replace(r#""logs""#, r#""nights":3,"logs""#),
            false,
        ),
    ] {
        assert_eq!(against(REFERENCE_SCHEMA, &text).is_ok(), good, "schema");
        assert_eq!(
            Reference::from_json(text.as_bytes(), &campaign).is_ok(),
            good,
            "reader"
        );
    }
}
