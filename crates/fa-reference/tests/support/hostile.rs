//! Attacks a parser with damaged copies of valid messages.
//!
//! [`attack`] makes a valid message, damages it, and lets the target judge what the
//! parser did with it. The same seed gives the same attack. JSON is damaged along its
//! own structure as well, so that what is wrong lies deep inside a message that can
//! be read. [`read_json`] is a second reader of JSON, written in another way than the
//! one under test. The two have to agree.
//!
//! `FA_HOSTILE_ROUNDS` and `FA_HOSTILE_SEED` make another or a longer attack.
#![allow(dead_code)]

use fa_reference::strict_json::{Json, Limits};
use std::collections::BTreeMap;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// SplitMix64.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        (self.roll() % limit as u64) as usize
    }

    pub fn one_in(&mut self, times: usize) -> bool {
        self.below(times) == 0
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }

    /// Never zero, and often at an end of the range or next to a power of two.
    pub fn number(&mut self) -> u64 {
        let number = match self.below(4) {
            0 => self.roll() % 20,
            1 => u64::MAX - self.roll() % 3,
            2 => (1 << self.below(64)) - self.roll() % 2,
            _ => self.roll(),
        };
        number.max(1)
    }

    pub fn bytes(&mut self, longest: usize) -> Vec<u8> {
        let length = self.below(longest + 1);
        (0..length).map(|_| self.roll() as u8).collect()
    }

    /// Letters, and what an encoder has to take care of.
    pub fn text(&mut self, longest: usize) -> String {
        const LETTERS: [char; 16] = [
            'a', 'Z', '7', '-', '"', '\\', '/', ' ', '\0', '\n', '\u{1f}', '\u{7f}', 'é', '文',
            '\u{2028}', '😀',
        ];
        let length = self.below(longest + 1);
        (0..length).map(|_| *self.pick(&LETTERS)).collect()
    }
}

/// A value as [`read_json`] understands it. Numbers keep their spelling.
#[derive(Clone, Debug, PartialEq)]
pub enum Plain {
    Null,
    Flag(bool),
    Number(String),
    Text(String),
    List(Vec<Plain>),
    Map(BTreeMap<String, Plain>),
}

impl Plain {
    pub fn is(&self, other: &Json) -> bool {
        match (self, other) {
            (Self::Null, Json::Null) => true,
            (Self::Flag(this), Json::Bool(that)) => this == that,
            (Self::Number(this), Json::Number(that)) => this == that.lexeme(),
            (Self::Text(this), Json::String(that)) => this == that,
            (Self::List(this), Json::Array(that)) => {
                this.len() == that.len() && this.iter().zip(that).all(|(this, that)| this.is(that))
            }
            (Self::Map(this), Json::Object(that)) => {
                this.len() == that.len()
                    && this
                        .iter()
                        .zip(that)
                        .all(|((name, this), (other, that))| name == other && this.is(that))
            }
            _ => false,
        }
    }

    pub fn field(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Map(fields) => fields.get(name),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Member {
    pub name: Range<usize>,
    /// From the name to the end of the value.
    pub whole: Range<usize>,
}

pub struct Document {
    /// If a name occurs twice in one object, its last value.
    pub value: Plain,
    pub repeated_name: bool,
    pub values: Vec<Range<usize>>,
    pub members: Vec<Member>,
    length: usize,
    depth: usize,
    items: usize,
    longest_text: usize,
}

impl Document {
    /// Whether the parser under test has to accept it under these limits.
    pub fn within(&self, limits: Limits) -> bool {
        !self.repeated_name
            && self.length <= limits.max_bytes
            && self.depth <= limits.max_depth
            && self.items <= limits.max_items
            && self.longest_text <= limits.max_string_bytes
    }
}

enum Token {
    /// True for an object.
    Open(bool),
    Close(bool),
    Comma,
    Colon,
    Text(String),
    Word(Plain),
}

fn tokens(text: &str) -> Option<Vec<(Token, Range<usize>)>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let start = at;
        at += 1;
        let token = match byte {
            b' ' | b'\t' | b'\n' | b'\r' => continue,
            b'{' | b'[' => Token::Open(byte == b'{'),
            b'}' | b']' => Token::Close(byte == b'}'),
            b',' => Token::Comma,
            b':' => Token::Colon,
            b'"' => {
                while *bytes.get(at)? != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at += 1;
                Token::Text(unescaped(&text[start + 1..at - 1])?)
            }
            _ => {
                while bytes
                    .get(at)
                    .is_some_and(|next| !b" \t\n\r,:[]{}\"".contains(next))
                {
                    at += 1;
                }
                Token::Word(word(&text[start..at])?)
            }
        };
        found.push((token, start..at));
    }
    Some(found)
}

/// Through UTF-16, in which half of a surrogate pair is no text.
fn unescaped(content: &str) -> Option<String> {
    let mut units = Vec::new();
    let mut rest = content.chars();
    while let Some(next) = rest.next() {
        if next < ' ' {
            return None;
        }
        if next != '\\' {
            units.extend_from_slice(next.encode_utf16(&mut [0; 2]));
            continue;
        }
        units.push(match rest.next()? {
            '"' => 0x22,
            '\\' => 0x5c,
            '/' => 0x2f,
            'b' => 8,
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'u' => {
                let mut unit = 0;
                for _ in 0..4 {
                    unit = unit * 16 + rest.next()?.to_digit(16)? as u16;
                }
                unit
            }
            _ => return None,
        });
    }
    String::from_utf16(&units).ok()
}

fn word(word: &str) -> Option<Plain> {
    match word {
        "null" => return Some(Plain::Null),
        "true" => return Some(Plain::Flag(true)),
        "false" => return Some(Plain::Flag(false)),
        _ => {}
    }
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let unsigned = word.strip_prefix('-').unwrap_or(word);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    let is_number = digits(whole)
        && (whole == "0" || !whole.starts_with('0'))
        && fraction.is_none_or(digits)
        && exponent.is_none_or(|part| digits(part.strip_prefix(['+', '-']).unwrap_or(part)));
    is_number.then(|| Plain::Number(word.to_owned()))
}

struct Container {
    start: usize,
    object: bool,
    list: Vec<Plain>,
    fields: BTreeMap<String, Plain>,
    name: Option<(String, Range<usize>)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Value,
    ValueOrClose,
    Name,
    NameOrClose,
    Colon,
    CommaOrClose,
    Nothing,
}

/// RFC 8259. `None` if it is not JSON.
pub fn read_json(bytes: &[u8]) -> Option<Document> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut document = Document {
        value: Plain::Null,
        repeated_name: false,
        values: Vec::new(),
        members: Vec::new(),
        length: bytes.len(),
        depth: 0,
        items: 0,
        longest_text: 0,
    };
    let mut open: Vec<Container> = Vec::new();
    let mut wanted = Wanted::Value;
    for (token, place) in tokens(text)? {
        if let Token::Text(text) = &token {
            document.longest_text = document.longest_text.max(text.len());
        }
        let (value, place) = match (token, wanted) {
            (Token::Open(object), Wanted::Value | Wanted::ValueOrClose) => {
                open.push(Container {
                    start: place.start,
                    object,
                    list: Vec::new(),
                    fields: BTreeMap::new(),
                    name: None,
                });
                document.depth = document.depth.max(open.len());
                wanted = if object {
                    Wanted::NameOrClose
                } else {
                    Wanted::ValueOrClose
                };
                continue;
            }
            (
                Token::Close(object),
                Wanted::ValueOrClose | Wanted::NameOrClose | Wanted::CommaOrClose,
            ) => {
                let closed = open.pop()?;
                if closed.object != object {
                    return None;
                }
                let value = if object {
                    Plain::Map(closed.fields)
                } else {
                    Plain::List(closed.list)
                };
                (value, closed.start..place.end)
            }
            (Token::Text(name), Wanted::Name | Wanted::NameOrClose) => {
                open.last_mut()?.name = Some((name, place));
                document.items += 1;
                wanted = Wanted::Colon;
                continue;
            }
            (Token::Colon, Wanted::Colon) => {
                wanted = Wanted::Value;
                continue;
            }
            (Token::Comma, Wanted::CommaOrClose) => {
                wanted = if open.last()?.object {
                    Wanted::Name
                } else {
                    Wanted::Value
                };
                continue;
            }
            (Token::Text(text), Wanted::Value | Wanted::ValueOrClose) => (Plain::Text(text), place),
            (Token::Word(word), Wanted::Value | Wanted::ValueOrClose) => (word, place),
            _ => return None,
        };
        document.items += 1;
        document.values.push(place.clone());
        let Some(around) = open.last_mut() else {
            document.value = value;
            wanted = Wanted::Nothing;
            continue;
        };
        if let Some((name, at)) = around.name.take() {
            document.members.push(Member {
                whole: at.start..place.end,
                name: at,
            });
            document.repeated_name |= around.fields.insert(name, value).is_some();
        } else {
            around.list.push(value);
        }
        wanted = Wanted::CommaOrClose;
    }
    (wanted == Wanted::Nothing).then_some(document)
}

/// What a message may contain, written down instead of programmed. It says for a
/// damaged message whether the parser has to take it or to refuse it.
pub enum Shape {
    Word(&'static str),
    Number(&'static str),
    Flag,
    /// Up to 2^64-1 as a string of digits, which has one spelling for each number.
    Whole {
        zero: bool,
    },
    /// Lower-case hexadecimal of at most so many bytes.
    Hex(usize),
    /// These fields and no others.
    Fields(&'static [(&'static str, Shape)]),
    Each {
        least: usize,
        most: usize,
        name: fn(&str) -> bool,
        value: &'static Shape,
    },
}

/// Whether it is the one spelling of a whole number.
pub fn is_whole(text: &str, zero: bool) -> bool {
    text.parse::<u128>().is_ok_and(|number| {
        number <= u128::from(u64::MAX) && (zero || number > 0) && number.to_string() == text
    })
}

impl Shape {
    pub fn fits(&self, value: &Plain) -> bool {
        match (self, value) {
            (Self::Word(word), Plain::Text(text)) => word == text,
            (Self::Number(number), Plain::Number(spelling)) => number == spelling,
            (Self::Flag, Plain::Flag(_)) => true,
            (Self::Whole { zero }, Plain::Text(text)) => is_whole(text, *zero),
            (Self::Hex(most), Plain::Text(text)) => {
                text.len() % 2 == 0
                    && text.len() / 2 <= *most
                    && text.chars().all(|digit| "0123456789abcdef".contains(digit))
            }
            (Self::Fields(shapes), Plain::Map(fields)) => {
                shapes.len() == fields.len()
                    && shapes
                        .iter()
                        .all(|(name, shape)| fields.get(*name).is_some_and(|it| shape.fits(it)))
            }
            (
                Self::Each {
                    least,
                    most,
                    name,
                    value,
                },
                Plain::Map(fields),
            ) => {
                (*least..=*most).contains(&fields.len())
                    && fields.iter().all(|(key, it)| name(key) && value.fits(it))
            }
            _ => false,
        }
    }
}

/// What the parser did with a message.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Taken,
    Refused(String),
}

/// The name of an error without what it carries.
pub fn reason(error: &impl std::fmt::Debug) -> String {
    let text = format!("{error:?}");
    let end = text
        .find(|letter: char| !letter.is_alphanumeric())
        .unwrap_or(text.len());
    text[..end].to_owned()
}

pub struct Target<'a> {
    pub name: &'a str,
    pub valid: &'a dyn Fn(&mut Dice) -> Vec<u8>,
    /// Damage it along the structure of JSON too.
    pub json: bool,
    /// Correct the lengths in a header. Without this, no damage behind it is ever read.
    pub mend: fn(&mut Vec<u8>),
    /// `Err` says which rule the parser has broken.
    pub judge: &'a dyn Fn(&[u8]) -> Result<Answer, String>,
}

pub fn no_header(_: &mut Vec<u8>) {}

#[derive(Debug)]
pub struct Found {
    pub what: String,
    /// The smallest message that still shows it.
    pub message: Vec<u8>,
}

#[derive(Debug)]
pub struct Report {
    pub name: String,
    pub seed: u64,
    pub untouched: usize,
    pub damaged_and_taken: usize,
    pub refused: BTreeMap<String, usize>,
}

impl Report {
    /// An attack that never gets past the first check proves nothing about the rest.
    pub fn reached(&self, reasons: &[&str]) {
        let missing: Vec<_> = reasons
            .iter()
            .filter(|reason| !self.refused.contains_key(**reason))
            .collect();
        assert!(missing.is_empty(), "never refused for {missing:?}: {self}");
        assert!(self.untouched > 0 && self.damaged_and_taken > 0, "{self}");
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let refused: Vec<_> = self
            .refused
            .iter()
            .map(|(reason, times)| format!("\"{reason}\":{times}"))
            .collect();
        write!(
            out,
            "{{\"schema\":\"fa.hostile-bytes/1\",\"target\":\"{}\",\"seed\":{},\"valid_and_taken\":{},\"damaged_and_taken\":{},\"refused\":{{{}}}}}",
            self.name,
            self.seed,
            self.untouched,
            self.damaged_and_taken,
            refused.join(",")
        )
    }
}

fn judged(target: &Target<'_>, message: &[u8]) -> Result<Answer, String> {
    catch_unwind(AssertUnwindSafe(|| (target.judge)(message))).unwrap_or_else(|panic| {
        let text = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("without a text");
        Err(format!("it panicked: {text}"))
    })
}

pub fn attack(target: &Target<'_>, seed: u64, rounds: usize) -> Result<Report, Found> {
    let mut dice = Dice::new(seed);
    let mut report = Report {
        name: target.name.to_owned(),
        seed,
        untouched: 0,
        damaged_and_taken: 0,
        refused: BTreeMap::new(),
    };
    for _ in 0..rounds {
        let valid = (target.valid)(&mut dice);
        let other = (target.valid)(&mut dice);
        let mut message = valid.clone();
        for _ in 0..dice.below(5) {
            if !(target.json && dice.below(4) > 0 && damage_json(&mut message, &other, &mut dice)) {
                damage_bytes(&mut message, &other, &mut dice);
            }
        }
        let untouched = message == valid;
        if !untouched && dice.one_in(2) {
            (target.mend)(&mut message);
        }
        match judged(target, &message) {
            Ok(Answer::Taken) if untouched => report.untouched += 1,
            Ok(Answer::Taken) => report.damaged_and_taken += 1,
            Ok(Answer::Refused(why)) if untouched => {
                let what = format!("it refused a valid message: {why}");
                return Err(Found { what, message });
            }
            Ok(Answer::Refused(why)) => *report.refused.entry(why).or_default() += 1,
            Err(what) => return Err(smallest(target, Found { what, message })),
        }
    }
    Ok(report)
}

pub const SEED: u64 = 20_261_229;
pub const ROUNDS: usize = 20_000;

fn from_outside(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    Some(text.parse().expect("a whole number"))
}

/// Attack it, and require that the attack got as far as every one of these reasons.
pub fn withstands(target: &Target<'_>, reasons: &[&str]) {
    let seed = from_outside("FA_HOSTILE_SEED").unwrap_or(SEED);
    let rounds = from_outside("FA_HOSTILE_ROUNDS").map_or(ROUNDS, |rounds| rounds as usize);
    match attack(target, seed, rounds) {
        Ok(report) => {
            println!("{report}");
            report.reached(reasons);
        }
        Err(found) => panic!(
            "{} with seed {seed}: {}\n{:?}\n{:02x?}",
            target.name,
            found.what,
            String::from_utf8_lossy(&found.message),
            found.message
        ),
    }
}

/// Leave out whatever is not needed to show it.
fn smallest(target: &Target<'_>, mut found: Found) -> Found {
    let mut tries = 2_000;
    let mut part = found.message.len().div_ceil(2);
    while part > 0 && tries > 0 {
        let mut start = 0;
        while start < found.message.len() && tries > 0 {
            tries -= 1;
            let mut shorter = found.message.clone();
            shorter.drain(start..(start + part).min(found.message.len()));
            let mut mended = shorter.clone();
            (target.mend)(&mut mended);
            let still = [shorter, mended].into_iter().find_map(|message| {
                let what = judged(target, &message).err()?;
                Some(Found { what, message })
            });
            match still {
                Some(smaller) => found = smaller,
                None => start += part,
            }
        }
        part /= 2;
    }
    found
}

fn replace(message: &mut Vec<u8>, place: Range<usize>, new: &[u8]) {
    let rest = message.split_off(place.end);
    message.truncate(place.start);
    message.extend_from_slice(new);
    message.extend_from_slice(&rest);
}

const PIECES: [&[u8]; 21] = [
    b"\"",
    b"\\",
    b"\\u0000",
    b"\\ud800",
    b"\\ud83d\\ude00",
    b"\\x41",
    b"{",
    b"}",
    b"]",
    b",",
    b":",
    b"//",
    b"1e999",
    b"-0",
    b"0",
    b" ",
    b"\0",
    // A byte order mark, a slash in two bytes and half of a pair. Only the first is UTF-8.
    b"\xef\xbb\xbf",
    b"\xc0\xaf",
    b"\xed\xa0\x80",
    b"@0",
];

fn damage_bytes(message: &mut Vec<u8>, other: &[u8], dice: &mut Dice) {
    let at = dice.below(message.len() + 1);
    let end = (at + 1 + dice.below(24)).min(message.len());
    match dice.below(9) {
        0 => {
            if let Some(byte) = message.get_mut(at) {
                *byte ^= 1 << dice.below(8);
            }
        }
        1 => replace(message, at..end, b""),
        2 => {
            let piece = message[at..end].to_vec();
            replace(message, at..at, &piece);
        }
        3 => {
            let piece = message[at..end].repeat(1 + dice.below(100));
            replace(message, at..at, &piece);
        }
        4 => message.truncate(at),
        5 => {
            let piece = dice.bytes(8);
            replace(message, at..at, &piece);
        }
        6 => {
            let from = dice.below(other.len() + 1);
            replace(message, at..message.len(), &other[from..]);
        }
        7 => replace(message, at..at, dice.pick(&PIECES)),
        _ => {
            // A number of 1, 2, 4 or 8 bytes, such as a length or a count.
            let width = 1 << dice.below(4);
            if let Some(place) = message.get_mut(at..at + width) {
                let old = place
                    .iter()
                    .fold(0_u64, |sum, byte| (sum << 8) | u64::from(*byte));
                let new = match dice.below(4) {
                    0 => old.wrapping_add(1),
                    1 => old.wrapping_sub(1),
                    2 => 0,
                    _ => u64::MAX,
                };
                place.copy_from_slice(&new.to_be_bytes()[8 - width..]);
            }
        }
    }
}

const VALUES: [&str; 24] = [
    "null",
    "true",
    "false",
    "0",
    "1",
    "2",
    "-0",
    "1.0",
    "1e0",
    "01",
    "18446744073709551616",
    "\"\"",
    "\"0\"",
    "\"1\"",
    "\"007\"",
    "\"+1\"",
    "\" 1\"",
    "\"１\"",
    "\"18446744073709551616\"",
    "\"abc\"",
    "\"AB\"",
    "\"ab\"",
    "[]",
    "{}",
];

fn hostile_value(own: &[u8], dice: &mut Dice) -> Vec<u8> {
    // Otherwise a few of these on top of each other make a message of many megabytes.
    let own = if own.len() < 40 { own } else { b"0" };
    match dice.below(6) {
        0 => {
            let deep = 1 + dice.below(200);
            [b"[".repeat(deep), own.to_vec(), b"]".repeat(deep)].concat()
        }
        1 => {
            let entries = vec![own; 1 + dice.below(80)];
            [&b"["[..], &entries.join(&b","[..]), b"]"].concat()
        }
        2 => format!("\"{}\"", "ab".repeat(dice.below(200))).into_bytes(),
        _ => dice.pick(&VALUES).as_bytes().to_vec(),
    }
}

/// False if it cannot be read any more, or has nothing to damage in this way.
fn damage_json(message: &mut Vec<u8>, other: &[u8], dice: &mut Dice) -> bool {
    let Some(document) = read_json(message) else {
        return false;
    };
    let place = dice.pick(&document.values).clone();
    let own = message[place.clone()].to_vec();
    if document.members.is_empty() || dice.one_in(3) {
        match dice.below(5) {
            0 => {
                let Some(from) = read_json(other) else {
                    return false;
                };
                let foreign = dice.pick(&from.values).clone();
                replace(message, place, &other[foreign]);
            }
            1 => replace(message, place.start..place.start, b" \t\r\n"),
            2 => respell(message, place, dice),
            _ => replace(message, place, &hostile_value(&own, dice)),
        }
        return true;
    }
    let member = dice.pick(&document.members).clone();
    let second = dice.pick(&document.members).clone();
    let name = message[member.name.clone()].to_vec();
    let whole = message[member.whole.clone()].to_vec();
    let start = member.whole.start;
    match dice.below(7) {
        0 => {
            let mut left_out = member.whole;
            if message.get(left_out.end) == Some(&b',') {
                left_out.end += 1;
            } else if start > 0 && message[start - 1] == b',' {
                left_out.start -= 1;
            }
            replace(message, left_out, b"");
        }
        1 => replace(message, start..start, &[whole.as_slice(), b","].concat()),
        2 => {
            let value = hostile_value(&own, dice);
            let twice = [name.as_slice(), b":", &value, b","].concat();
            replace(message, start..start, &twice);
        }
        3 => {
            let value = hostile_value(&own, dice);
            let unknown = [&b"\"allowed\":"[..], &value, b","].concat();
            replace(message, start..start, &unknown);
        }
        4 => {
            let new = message[second.name].to_vec();
            replace(message, member.name, &new);
        }
        5 => respell(message, member.name, dice),
        _ => {
            // Another order means the same.
            let (first, last) = if start < second.whole.start {
                (member.whole, second.whole)
            } else {
                (second.whole, member.whole)
            };
            if first.end <= last.start {
                let (early, late) = (
                    message[first.clone()].to_vec(),
                    message[last.clone()].to_vec(),
                );
                replace(message, last, &early);
                replace(message, first, &late);
            }
        }
    }
    true
}

/// Write one letter of a string as an escape. It is the same string.
fn respell(message: &mut Vec<u8>, place: Range<usize>, dice: &mut Dice) {
    if message[place.start] != b'"' || place.len() < 3 {
        return;
    }
    let at = place.start + 1 + dice.below(place.len() - 2);
    if message[at].is_ascii_alphanumeric() && !message[place.start..at].contains(&b'\\') {
        let escape = format!("\\u{:04x}", message[at]);
        replace(message, at..at + 1, escape.as_bytes());
    }
}
