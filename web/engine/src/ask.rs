//! How a question is read and a reply is written, for the programs that answer in JSON.
//!
//! A request that makes no sense gets `{"ok":false,"why":"…"}`. A refusal by the reference crate is an
//! answer, so it comes back inside an `"ok":true` reply under the name of its `Error` variant.

use std::collections::BTreeSet;
use std::fmt::{Debug, Write};

use fa_reference::strict_json::{self, Json, Limits};

const MAX_REQUEST: usize = 256 * 1024;

/// The reply, or why the request made no sense.
pub type Reply = Result<String, String>;

/// Reads one question, gives its operation to `choose`, and wraps what comes back.
pub fn answer(request: &[u8], choose: impl FnOnce(&str, Ask) -> Reply) -> String {
    let limits = Limits {
        max_bytes: MAX_REQUEST,
        max_depth: 8,
        max_items: 20_000,
        max_string_bytes: 32 * 1024,
    };
    let reply = strict_json::parse(request, limits)
        .map_err(|error| format!("The request is not JSON: {:?}", error.kind))
        .and_then(|json| {
            let ask = Ask(&json);
            choose(ask.text("op")?, ask)
        });
    match reply {
        Ok(body) => format!("{{\"ok\":true,{body}}}"),
        Err(why) => format!("{{\"ok\":false,\"why\":{}}}", quote(&why)),
    }
}

pub fn no_such(op: &str) -> Reply {
    Err(format!("There is no operation called {op}"))
}

/* ---------- Reading ---------- */

#[derive(Clone, Copy)]
pub struct Ask<'a>(pub &'a Json);

pub fn int(value: &Json) -> Result<i64, String> {
    match value {
        Json::Number(number) => number.lexeme().parse().ok(),
        _ => None,
    }
    .ok_or_else(|| "Expected a whole number".into())
}

pub fn node(value: &Json) -> Result<usize, String> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| "Expected a node".into())
}

impl<'a> Ask<'a> {
    pub fn get(self, key: &str) -> Result<&'a Json, String> {
        self.0.get(key).ok_or_else(|| format!("{key} is missing"))
    }
    pub fn text(self, key: &str) -> Result<&'a str, String> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| format!("{key} must be text"))
    }
    pub fn number(self, key: &str) -> Result<u64, String> {
        self.get(key)?
            .as_u64()
            .ok_or_else(|| format!("{key} must be a whole number"))
    }
    pub fn flag(self, key: &str) -> Result<bool, String> {
        self.get(key)?
            .as_bool()
            .ok_or_else(|| format!("{key} must be true or false"))
    }
    pub fn list(self, key: &str) -> Result<&'a [Json], String> {
        self.get(key)?
            .as_array()
            .ok_or_else(|| format!("{key} must be a list"))
    }
    pub fn asks(self, key: &str) -> Result<impl Iterator<Item = Ask<'a>>, String> {
        Ok(self.list(key)?.iter().map(Ask))
    }
    pub fn nodes(self, key: &str) -> Result<BTreeSet<usize>, String> {
        self.list(key)?.iter().map(node).collect()
    }
    pub fn ints(self, key: &str) -> Result<Vec<i64>, String> {
        self.list(key)?.iter().map(int).collect()
    }
}

/* ---------- Writing ---------- */

pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn list<T>(items: impl IntoIterator<Item = T>, write: impl FnMut(T) -> String) -> String {
    let items: Vec<String> = items.into_iter().map(write).collect();
    format!("[{}]", items.join(","))
}

/// The name of an `Error` variant, or null when nothing was refused.
pub fn outcome<T, E: Debug>(result: &Result<T, E>) -> String {
    match result {
        Ok(_) => "null".into(),
        Err(error) => quote(&format!("{error:?}")),
    }
}
