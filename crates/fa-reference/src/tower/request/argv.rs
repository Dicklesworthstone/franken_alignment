//! One Tower request from command-line words.
//!
//! `VERB ADDRESS [--name value | --name]... [--key KEY] [--id ID]`. A name is
//! an argument field of the wire with `-` for `_`. Its value is carried as the
//! exact text given, and a name without a value as `true`. The words become the
//! ordinary JSON document and pass through [`decode_request`], so this accepts
//! nothing the wire refuses and keeps no second list of arguments. It reads no
//! file, opens no connection and grants nothing.

use super::{
    Json, Limits, MAX_REQUEST_BYTES, MAX_REQUEST_DEPTH, MAX_REQUEST_ITEMS,
    MAX_REQUEST_STRING_BYTES, REQUEST_SCHEMA, TowerDecodingError, decode_request, object_json,
    quote, strict_json,
};
use crate::address_resolver::Address;
use crate::tower::{TowerRequest, Verb, VerbClass};
use std::collections::BTreeMap;
use std::fmt;

pub const ARGV_USAGE: &str = "VERB fa://TENANT/KIND/ID[@GENERATION] [--NAME VALUE | --NAME]... [--arguments JSON] [--key KEY] [--id ID]";

/// What is wrong with the words, and what would change it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TowerArgvError {
    MissingVerb,
    UnknownVerb(String),
    MissingAddress(Verb),
    InvalidAddress(String),
    UnexpectedWord(String),
    MissingValue(&'static str),
    RepeatedOption(String),
    MixedArguments,
    InvalidArguments,
    MissingKey(Verb),
    Rejected(Verb, TowerDecodingError),
}

impl fmt::Display for TowerArgvError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingVerb => write!(formatter, "no verb given; usage: {ARGV_USAGE}"),
            Self::UnknownVerb(word) => {
                write!(formatter, "{word:?} is not a registered verb; use one of")?;
                for verb in Verb::ALL {
                    write!(formatter, " {}", verb.as_str())?;
                }
                Ok(())
            }
            Self::MissingAddress(verb) => write!(
                formatter,
                "{} needs the address it acts on, as fa://TENANT/KIND/ID[@GENERATION]",
                verb.as_str()
            ),
            Self::InvalidAddress(word) => write!(
                formatter,
                "{word:?} is not a canonical address; write fa://TENANT/KIND/ID[@GENERATION] with a registered kind and no leading zeros"
            ),
            Self::UnexpectedWord(word) => write!(
                formatter,
                "{word:?} belongs to no option; give each argument as --NAME VALUE"
            ),
            Self::MissingValue(name) => write!(formatter, "--{name} needs a value"),
            Self::RepeatedOption(name) => write!(formatter, "--{name} is given twice; keep one"),
            Self::MixedArguments => formatter.write_str(
                "--arguments already holds the whole argument object; drop the named arguments or move them into it",
            ),
            Self::InvalidArguments => {
                formatter.write_str("--arguments must be one JSON object with no repeated field")
            }
            Self::MissingKey(verb) => write!(
                formatter,
                "{} needs --key, the number of its request, operation, campaign or round, so that a retry is the same request",
                verb.as_str()
            ),
            Self::Rejected(verb, error) => write!(
                formatter,
                "{error}: {} does not take these arguments at this address; docs/TOWER_REQUEST.md lists the ones it takes",
                verb.as_str()
            ),
        }
    }
}

impl std::error::Error for TowerArgvError {}

/// Read one request from words such as `next fa://1/run/3@2 --max-cost 8`.
pub fn request_from_words(words: &[String]) -> Result<TowerRequest, TowerArgvError> {
    let (word, rest) = words.split_first().ok_or(TowerArgvError::MissingVerb)?;
    let verb: Verb = word
        .parse()
        .map_err(|_| TowerArgvError::UnknownVerb(word.clone()))?;
    let (address, mut rest) = rest
        .split_first()
        .filter(|(word, _)| !word.starts_with("--"))
        .ok_or(TowerArgvError::MissingAddress(verb))?;
    if !Address::parse(address).is_ok_and(|parsed| parsed.canonical_string() == *address) {
        return Err(TowerArgvError::InvalidAddress(address.clone()));
    }

    let (mut key, mut id, mut whole) = (None, None, None);
    let mut named = BTreeMap::new();
    while let Some((word, tail)) = rest.split_first() {
        let name = word
            .strip_prefix("--")
            .filter(|name| {
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|byte| byte == b'-' || byte.is_ascii_lowercase())
            })
            .ok_or_else(|| TowerArgvError::UnexpectedWord(word.clone()))?;
        let value = tail.first().filter(|value| !value.starts_with("--"));
        rest = &tail[usize::from(value.is_some())..];
        let repeated = match name {
            "key" => key
                .replace(value.ok_or(TowerArgvError::MissingValue("key"))?)
                .is_some(),
            "id" => id
                .replace(value.ok_or(TowerArgvError::MissingValue("id"))?)
                .is_some(),
            "arguments" => whole
                .replace(value.ok_or(TowerArgvError::MissingValue("arguments"))?)
                .is_some(),
            _ => named
                .insert(
                    name.replace('-', "_"),
                    value.map_or_else(|| "true".to_owned(), |value| quote(value)),
                )
                .is_some(),
        };
        if repeated {
            return Err(TowerArgvError::RepeatedOption(name.to_owned()));
        }
    }

    let arguments = match whole {
        Some(_) if !named.is_empty() => return Err(TowerArgvError::MixedArguments),
        // Read on its own first: text that is not one complete object cannot
        // close this field early and supply another part of the request.
        Some(text) => match strict_json::parse(
            text.as_bytes(),
            Limits {
                max_bytes: MAX_REQUEST_BYTES,
                max_depth: MAX_REQUEST_DEPTH,
                max_items: MAX_REQUEST_ITEMS,
                max_string_bytes: MAX_REQUEST_STRING_BYTES,
            },
        ) {
            Ok(Json::Object(_)) => text.clone(),
            _ => return Err(TowerArgvError::InvalidArguments),
        },
        None if named.is_empty() => "null".to_owned(),
        None => {
            let fields: Vec<_> = named
                .iter()
                .map(|(name, value)| (name.as_str(), value.clone()))
                .collect();
            object_json(&fields)
        }
    };
    let document = object_json(&[
        ("schema_version", quote(REQUEST_SCHEMA)),
        (
            "operation_id",
            id.map_or_else(|| quote(&format!("fa-{}", verb.as_str())), |id| quote(id)),
        ),
        ("address", quote(address)),
        ("verb", quote(verb.as_str())),
        ("arguments", arguments),
        (
            "idempotency_key",
            key.map_or_else(|| "null".to_owned(), |key| quote(key)),
        ),
    ]);
    decode_request(document.as_bytes()).map_err(|error| {
        let keyed = verb.class() == VerbClass::Mutation
            || matches!(verb, Verb::Replay | Verb::PolicyReplay);
        if keyed && key.is_none() && error == TowerDecodingError::MalformedRequest {
            TowerArgvError::MissingKey(verb)
        } else {
            TowerArgvError::Rejected(verb, error)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = "fa://1/run/3@2";

    fn words(line: &[&str]) -> Vec<String> {
        line.iter().map(|word| (*word).to_owned()).collect()
    }

    /// The request a person would otherwise have written out as a file.
    fn by_hand(verb: &str, id: &str, arguments: &str, key: &str) -> TowerRequest {
        let document = format!(
            r#"{{"schema_version":"fa.tower_request/1","operation_id":"{id}","address":"{RUN}","verb":"{verb}","arguments":{arguments},"idempotency_key":{key}}}"#
        );
        decode_request(document.as_bytes()).unwrap()
    }

    #[test]
    fn words_and_the_hand_written_document_are_the_same_request() {
        let read = |line: &[&str]| request_from_words(&words(line)).unwrap();
        assert_eq!(
            read(&["get", RUN]),
            by_hand("get", "fa-get", "null", "null")
        );
        assert_eq!(
            read(&[
                "tail",
                RUN,
                "--since-seq",
                "0",
                "--max-events",
                "64",
                "--id",
                "tail-1"
            ]),
            by_hand(
                "tail",
                "tail-1",
                r#"{"since_seq":"0","max_events":"64"}"#,
                "null"
            )
        );
        assert_eq!(
            read(&["related", RUN, "--relation", "provenance"]),
            by_hand(
                "related",
                "fa-related",
                r#"{"relation":"provenance"}"#,
                "null"
            )
        );
        // A name without a value is a switch, before another name or at the end.
        for line in [
            ["situation", RUN, "--request-links", "--cursor", "17"],
            ["situation", RUN, "--cursor", "17", "--request-links"],
        ] {
            assert_eq!(
                read(&line),
                by_hand(
                    "situation",
                    "fa-situation",
                    r#"{"request_links":true,"cursor":"17"}"#,
                    "null"
                )
            );
        }
        // The largest number stays exact; no value passes through a float.
        assert_eq!(
            read(&["next", RUN, "--max-cost", "18446744073709551615"]).arguments,
            crate::tower::ReadArguments::Next { max_cost: u64::MAX }
        );
    }

    #[test]
    fn a_proposal_keeps_its_exact_bytes_and_needs_its_own_key() {
        let proposal = r#"{"request":"7","proposal":{"target":{"adapter":"1","object":"2","contract_version":"3","expected_version":"4","generation":"5"},"payload_hex":"00ff225c","units":"4","deadline":"7","expected_policy_epoch":"0"}}"#;
        let line = ["propose", RUN, "--arguments", proposal, "--key", "7"];
        assert_eq!(
            request_from_words(&words(&line)).unwrap(),
            by_hand("propose", "fa-propose", proposal, r#""7""#)
        );
        assert_eq!(
            request_from_words(&words(&line[..4])),
            Err(TowerArgvError::MissingKey(Verb::Propose))
        );
        assert_eq!(
            request_from_words(&words(&[
                "propose",
                RUN,
                "--arguments",
                proposal,
                "--key",
                "8"
            ])),
            Err(TowerArgvError::Rejected(
                Verb::Propose,
                TowerDecodingError::MalformedRequest
            ))
        );
    }

    #[test]
    fn words_that_say_something_else_are_refused_with_the_reason() {
        let address = |word: &str| TowerArgvError::InvalidAddress(word.to_owned());
        let rejected = |verb| TowerArgvError::Rejected(verb, TowerDecodingError::MalformedRequest);
        for (line, expected) in [
            (vec![], TowerArgvError::MissingVerb),
            (
                vec!["status", RUN],
                TowerArgvError::UnknownVerb("status".to_owned()),
            ),
            (vec!["get"], TowerArgvError::MissingAddress(Verb::Get)),
            (
                vec!["get", "--id", "x"],
                TowerArgvError::MissingAddress(Verb::Get),
            ),
            (vec!["get", "run/3"], address("run/3")),
            (vec!["get", "fa://1/run/3@02"], address("fa://1/run/3@02")),
            (
                vec!["get", RUN, "now"],
                TowerArgvError::UnexpectedWord("now".to_owned()),
            ),
            (
                vec!["get", RUN, "--"],
                TowerArgvError::UnexpectedWord("--".to_owned()),
            ),
            (vec!["get", RUN, "--id"], TowerArgvError::MissingValue("id")),
            (
                vec!["next", RUN, "--max-cost", "8", "--max-cost", "9"],
                TowerArgvError::RepeatedOption("max-cost".to_owned()),
            ),
            (
                vec![
                    "next",
                    RUN,
                    "--arguments",
                    r#"{"max_cost":"8"}"#,
                    "--max-cost",
                    "8",
                ],
                TowerArgvError::MixedArguments,
            ),
            // Names and spellings the wire does not have are refused by the wire.
            (vec!["next", RUN, "--max-price", "8"], rejected(Verb::Next)),
            (vec!["next", RUN, "--max-cost", "08"], rejected(Verb::Next)),
            (vec!["next", RUN, "--max-cost"], rejected(Verb::Next)),
            (vec!["get", RUN, "--max-cost", "8"], rejected(Verb::Get)),
        ] {
            let error = request_from_words(&words(&line)).unwrap_err();
            assert_eq!(error, expected, "{line:?}");
            assert!(!error.to_string().is_empty());
        }
    }

    #[test]
    fn argument_text_cannot_supply_another_part_of_the_request() {
        for text in [
            r#"null,"verb":"fence""#,
            r#"{},"idempotency_key":"7""#,
            r#"{"max_cost":"8","max_cost":"9"}"#,
            r#"["max_cost"]"#,
            "null",
            "",
        ] {
            assert_eq!(
                request_from_words(&words(&["next", RUN, "--arguments", text])),
                Err(TowerArgvError::InvalidArguments),
                "{text}"
            );
        }
        // Quotes and backslashes in a named value stay inside that value.
        assert!(
            request_from_words(&words(&["get", RUN, "--id", "a\",\"verb\":\"fence"]))
                .is_ok_and(|request| request.verb == Verb::Get
                    && request.operation_id == "a\",\"verb\":\"fence")
        );
    }

    #[test]
    fn every_registered_verb_is_accepted_exactly_when_the_wire_accepts_it() {
        for verb in Verb::ALL {
            let document = format!(
                r#"{{"schema_version":"fa.tower_request/1","operation_id":"fa-{0}","address":"{RUN}","verb":"{0}","arguments":null,"idempotency_key":null}}"#,
                verb.as_str()
            );
            assert_eq!(
                request_from_words(&words(&[verb.as_str(), RUN])).ok(),
                decode_request(document.as_bytes()).ok(),
                "{}",
                verb.as_str()
            );
        }
    }
}
