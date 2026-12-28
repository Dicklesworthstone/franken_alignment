//! `fa VERB ADDRESS ...`: one Tower request typed as a command.
//!
//! Without a profile it prints the request document and opens nothing, so the
//! same words can fill a file for `tower-exchange`. With a profile it sends that
//! one request through the existing client and prints the reply unchanged. A
//! profile names an endpoint; what the caller may do is decided by the server.
//!
//! `fa doctor` is the one exception: it checks this program itself and asks no server.
use fa_reference::tower::{ARGV_USAGE, encode_request, request_from_words};
use std::io::Write;
use std::path::Path;

const ACTOR: &str = "--as-actor";
const OPERATOR: &str = "--as-operator";

struct Connection<'a> {
    operator: bool,
    profile: &'a Path,
}

fn usage(problem: &str) -> String {
    format!("{problem}; usage: fa {ARGV_USAGE} [{ACTOR} PROFILE | {OPERATOR} PROFILE]")
}

/// Take the connection option out of the words. Every other word, wherever it
/// stands, stays in order for the request.
fn connection(words: &[String]) -> Result<(Option<Connection<'_>>, Vec<String>), String> {
    let mut selected = None;
    let mut request = Vec::with_capacity(words.len());
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word != ACTOR && word != OPERATOR {
            request.push(word.clone());
            continue;
        }
        let profile = words
            .next()
            .filter(|value| !value.is_empty() && !value.starts_with("--"))
            .ok_or_else(|| usage(&format!("{word} needs a profile file")))?;
        let found = Connection {
            operator: word == OPERATOR,
            profile: Path::new(profile),
        };
        if selected.replace(found).is_some() {
            return Err(usage("one request goes to one server as one role"));
        }
    }
    Ok((selected, request))
}

pub(crate) fn command(words: &[String], output: &mut impl Write) -> Result<(), String> {
    if let [verb, rest @ ..] = words
        && verb == "doctor"
    {
        return crate::doctor::command(rest, output);
    }
    let (connection, words) = connection(words)?;
    // The whole request is read and checked before any profile is opened.
    let request = request_from_words(&words).map_err(|error| error.to_string())?;
    let Some(connection) = connection else {
        let document = encode_request(&request).map_err(|error| error.to_string())?;
        return writeln!(output, "{document}")
            .and_then(|()| output.flush())
            .map_err(|error| error.to_string());
    };
    #[cfg(target_os = "linux")]
    return crate::workflow::actor_service::tower_request_command(
        connection.operator,
        connection.profile,
        request,
        output,
    );
    #[cfg(not(target_os = "linux"))]
    return Err(format!(
        "sending as {} with {} requires Linux peer credentials; leave the profile out to print the request",
        if connection.operator {
            "operator"
        } else {
            "actor"
        },
        connection.profile.display()
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::tower::{Verb, decode_request};

    const RUN: &str = "fa://1/run/3@2";

    fn run(line: &[&str]) -> (Result<(), String>, String) {
        let args = line.iter().map(|word| (*word).to_owned()).collect();
        let mut output = Vec::new();
        let result = crate::command_with_output(args, &mut output);
        (result, String::from_utf8(output).unwrap())
    }

    #[test]
    fn without_a_profile_the_command_prints_one_document_the_wire_accepts() {
        let (result, printed) = run(&["fa", "tail", RUN, "--since-seq", "0", "--max-events", "8"]);
        result.unwrap();
        assert_eq!(printed.lines().count(), 1);
        let request = decode_request(printed.trim_end().as_bytes()).unwrap();
        assert_eq!(request.verb, Verb::Tail);
        assert_eq!(request.address.canonical_string(), RUN);
        assert_eq!(encode_request(&request).unwrap(), printed.trim_end());
    }

    #[test]
    fn a_bad_request_is_explained_before_any_profile_is_opened() {
        for (line, reason) in [
            (vec!["fa"], "no verb given"),
            (vec!["fa", "status", RUN], "not a registered verb"),
            (vec!["fa", "get", RUN, ACTOR], "needs a profile file"),
            (
                vec!["fa", "get", RUN, ACTOR, OPERATOR],
                "needs a profile file",
            ),
            (
                vec!["fa", "get", RUN, ACTOR, "missing", OPERATOR, "missing"],
                "one role",
            ),
            (
                vec!["fa", ACTOR, "missing", "get", "run/3"],
                "not a canonical address",
            ),
        ] {
            let (result, printed) = run(&line);
            let error = result.unwrap_err();
            assert!(error.contains(reason), "{line:?}: {error}");
            assert!(printed.is_empty());
        }
    }

    #[test]
    fn a_profile_that_cannot_be_used_never_falls_back_to_printing() {
        for role in [ACTOR, OPERATOR] {
            // The option may stand anywhere; the request itself is valid.
            for line in [
                ["fa", "get", RUN, role, "/missing/fa-profile.json"],
                ["fa", role, "/missing/fa-profile.json", "get", RUN],
            ] {
                let (result, printed) = run(&line);
                assert!(result.is_err(), "{line:?}");
                assert!(printed.is_empty());
            }
        }
    }
}
