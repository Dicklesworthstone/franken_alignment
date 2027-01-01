//! Errands: what an AI may have done outside, with a key that it never holds.
//!
//! An approved command runs in a place without a network and without a key. What needs
//! both is an errand. The operator gives it a name, one program with fixed arguments, the
//! key for that program, and a limit for the text that the AI may add. The AI asks for
//! `errand NAME` and writes the text below. Exactly that is what the judges and the person
//! see, and the runner starts the program at most once, like every other command.
//!
//! The key goes from its file to this one program. If it turns up in what the program
//! writes, as it is or as hexadecimal or base64 text, nothing of that is shown or kept.
//! The file should hold the key and nothing else. In one that holds more, every word of 16
//! bytes or more counts as the key.

use crate::config::{Fields, absolute, object, read_regular, text};
use crate::program::{Captured, Ending, Finished, Limits, NotStarted, Program, hex_text};
use fa_reference::strict_json::Json;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::process::Stdio;

pub(super) const REFUSED: &str =
    "there is no such errand, or its text is too long; nothing was started";
pub(super) const WITHHELD: &str = "it ran, but what it wrote is not shown";
pub(super) const ARRIVED: &str =
    "nobody saw how it ended, but its text has arrived; it need not be sent again";

const MAX_ERRANDS: usize = 16;
const MAX_NAME_BYTES: usize = 64;
const MIN_KEY_BYTES: usize = 8;
pub(super) const MAX_KEY_BYTES: usize = 4096;
/// A line or a word of the key file is looked for alone if it has as many bytes.
const MIN_PART_BYTES: usize = 16;
/// So much more output is looked at than is kept, or the end of what is kept could be the
/// beginning of the key. Hexadecimal text of the longest key, with room for line breaks.
const LOOK_FURTHER: usize = 4 * MAX_KEY_BYTES;

pub(super) struct Errand {
    program: Program,
    /// Asks outside whether a text is there. It gets the same text and the same key.
    arrived: Option<Program>,
    key_file: PathBuf,
    /// The program finds the key under this name in its environment. `None`: one of its
    /// arguments names the file.
    key_name: Option<String>,
    text_bytes: usize,
}

#[derive(Default)]
pub(super) struct Errands(BTreeMap<String, Errand>);

/// What a published text asks for.
pub(super) enum Asked<'a> {
    Command,
    /// This errand. Its text begins at this byte.
    Errand(&'a Errand, usize),
    Refused,
}

impl Errand {
    fn read(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value, "errand")?;
        let errand = Self {
            program: Program::read(fields.object("program")?)?,
            arrived: match fields.optional("arrived") {
                None => None,
                Some(program) => Some(Program::read(Fields::new(program, "arrived")?)?),
            },
            key_file: absolute(fields.text("key_file")?)?,
            key_name: match fields.take("key_name")? {
                Json::Null => None,
                name => Some(text(name)?),
            },
            text_bytes: fields.usize("text_bytes")?,
        };
        fields.end()?;
        match &errand.key_name {
            None if errand.programs().any(|it| !it.names_file(&errand.key_file)) => Err(
                "an errand's program gets its key under key_name, or an argument names key_file"
                    .into(),
            ),
            Some(name)
                if name.is_empty()
                    || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    || errand.programs().any(|it| it.has_set(name)) =>
            {
                Err("key_name is a new name for the environment of the errand's program".into())
            }
            _ => Ok(errand),
        }
    }

    fn programs(&self) -> impl Iterator<Item = &Program> {
        std::iter::once(&self.program).chain(&self.arrived)
    }

    /// Read anew for every errand, so a key that was replaced or taken away counts at once.
    /// Nobody but `owner` may be able to read it.
    pub(super) fn key(&self, owner: u32) -> Result<Vec<u8>, String> {
        let about = |what: String| format!("the key file {} {what}", self.key_file.display());
        let found = fs::symlink_metadata(&self.key_file)
            .map_err(|error| about(format!("cannot be used: {error}")))?;
        if !found.is_file() {
            return Err(about("is not a regular file".into()));
        }
        if found.uid() != owner || found.mode() & 0o077 != 0 {
            return Err(about(
                "must belong to the account of this runner and be closed to all others".into(),
            ));
        }
        let mut key = read_regular(&self.key_file, MAX_KEY_BYTES + 1)?;
        for end in *b"\n\r" {
            if key.last() == Some(&end) {
                key.pop();
            }
        }
        if key.len() > MAX_KEY_BYTES || dense(&key).len() < MIN_KEY_BYTES || key.contains(&0) {
            return Err(about(format!(
                "does not hold a key of {MIN_KEY_BYTES} to {MAX_KEY_BYTES} bytes"
            )));
        }
        Ok(key)
    }

    /// Do it once. The input is the stored text of the AI, first line included. True: the
    /// program wrote the key, so its output is gone.
    pub(super) fn run(
        &self,
        input: File,
        text_at: usize,
        limits: &Limits,
        allowed: impl FnMut() -> Result<(), String>,
    ) -> Result<(Finished, bool), NotStarted> {
        self.start(&self.program, input, text_at, limits, allowed)
    }

    /// Ask outside whether the text is there, because nobody saw how its errand ended. Only
    /// a clear yes counts: everything else leaves it unknown.
    pub(super) fn has_arrived(
        &self,
        input: File,
        text_at: usize,
        limits: &Limits,
        allowed: impl FnMut() -> Result<(), String>,
    ) -> bool {
        self.arrived.as_ref().is_some_and(|program| {
            let asked = self.start(program, input, text_at, limits, allowed);
            matches!(asked, Ok((finished, _)) if finished.ending == Ending::Exited(0))
        })
    }

    fn start(
        &self,
        program: &Program,
        mut input: File,
        text_at: usize,
        limits: &Limits,
        allowed: impl FnMut() -> Result<(), String>,
    ) -> Result<(Finished, bool), NotStarted> {
        // The runner has just written this file itself.
        let owner = input
            .metadata()
            .map_err(|error| NotStarted(format!("cannot look at the errand's text: {error}")))?
            .uid();
        let key = self.key(owner).map_err(NotStarted)?;
        input
            .seek(SeekFrom::Start(text_at as u64))
            .map_err(|error| NotStarted(format!("cannot read the text of the errand: {error}")))?;
        let program = match &self.key_name {
            Some(name) => program.with_secret(name, key.clone()),
            None => program.clone(),
        };
        let wider = Limits {
            output: limits.output + LOOK_FURTHER,
            ..*limits
        };
        let mut finished = program.run_on(Stdio::from(input), &wider, allowed)?;
        // A program that opens the file itself may have found a newer key there.
        let keys = [Some(key), self.key(owner).ok()];
        let streams = [&mut finished.stdout, &mut finished.stderr];
        let withheld = streams
            .iter()
            .any(|stream| keys.iter().flatten().any(|key| shows(key, &stream.bytes)));
        for stream in streams {
            if withheld {
                *stream = Captured::default();
            }
            stream.bytes.truncate(limits.output);
        }
        Ok((finished, withheld))
    }
}

impl Errands {
    pub(super) fn read(value: Json) -> Result<Self, String> {
        let mut errands = BTreeMap::new();
        for (name, value) in object(value, "errands")? {
            let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
            if name.is_empty() || name.len() > MAX_NAME_BYTES || !name.bytes().all(plain) {
                return Err("an errand's name has small letters, digits and hyphens".into());
            }
            let errand = Errand::read(value).map_err(|error| format!("errand {name}: {error}"))?;
            errands.insert(name, errand);
        }
        if !(1..=MAX_ERRANDS).contains(&errands.len()) {
            return Err(format!(
                "name 1 to {MAX_ERRANDS} errands, or leave them out"
            ));
        }
        Ok(Self(errands))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[cfg(target_os = "linux")]
    pub(super) fn programs(&self) -> impl Iterator<Item = &Program> {
        self.0.values().flat_map(Errand::programs)
    }

    /// The name of each errand and the file with its key.
    #[cfg(target_os = "linux")]
    pub(super) fn keys(&self) -> impl Iterator<Item = (&String, &PathBuf)> {
        self.0.iter().map(|(name, errand)| (name, &errand.key_file))
    }

    /// The errand of this text and where its text begins, if somebody outside can be asked
    /// whether that has arrived.
    pub(super) fn question(&self, payload: &[u8]) -> Option<(&Errand, usize)> {
        match self.asked(payload) {
            Asked::Errand(errand, text_at) if errand.arrived.is_some() => Some((errand, text_at)),
            _ => None,
        }
    }

    /// If the first word is `errand`, this is never a command, even if the operator has named
    /// no errands. Otherwise a shell would carry out the letter below it line by line.
    pub(super) fn asked(&self, payload: &[u8]) -> Asked<'_> {
        let goes_on = |b: &u8| b.is_ascii_alphanumeric() || b"_-./".contains(b);
        match payload.trim_ascii_start().strip_prefix(b"errand") {
            Some(rest) if !rest.first().is_some_and(goes_on) => {}
            _ => return Asked::Command,
        }
        let end = payload.iter().position(|b| *b == b'\n');
        let line = &payload[..end.unwrap_or(payload.len())];
        let text_at = end.map_or(payload.len(), |end| end + 1);
        let name = line.strip_prefix(b"errand ").unwrap_or_default();
        match str::from_utf8(name).ok().and_then(|name| self.0.get(name)) {
            Some(errand) if payload.len() - text_at <= errand.text_bytes => {
                Asked::Errand(errand, text_at)
            }
            _ => Asked::Refused,
        }
    }
}

/// Without line breaks and blanks, and with one alphabet for both kinds of base64.
fn dense(bytes: &[u8]) -> Vec<u8> {
    let visible = bytes.iter().filter(|b| !b.is_ascii_whitespace());
    visible
        .map(|b| match b {
            b'-' => b'+',
            b'_' => b'/',
            other => *other,
        })
        .collect()
}

/// The characters of base64 text that depend on `bytes` alone, if `before` other bytes
/// stand in front of them in their group of three.
fn base64(bytes: &[u8], before: usize) -> Vec<u8> {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let all = [&[0; 2][..before], bytes].concat();
    ((8 * before).div_ceil(6)..8 * all.len() / 6)
        .map(|place| {
            let (byte, bit) = (6 * place / 8, 6 * place % 8);
            let next = all.get(byte + 1).copied().unwrap_or(0);
            let pair = u16::from_be_bytes([all[byte], next]);
            LETTERS[usize::from((pair >> (10 - bit)) & 63)]
        })
        .collect()
}

/// Whether the key is in there, or a line or a long word of its file. Somebody who wants to
/// hide it will find a form that this does not know. It is for servers and programs that say
/// too much.
pub(super) fn shows(key: &[u8], written: &[u8]) -> bool {
    let written = dense(written);
    let small = written.to_ascii_lowercase();
    let holds = |text: &[u8], part: &[u8]| text.windows(part.len()).any(|at| at == part);
    // The first and the last line of a PEM file are the same in all of them.
    let lines = || {
        key.split(|b| *b == b'\n')
            .map(<[u8]>::trim_ascii)
            .filter(|line| !line.starts_with(b"-----"))
    };
    let between = |b: &u8| b.is_ascii_whitespace() || b"\"',;".contains(b);
    let words = lines().flat_map(|line| line.split(between));
    let mut parts: Vec<&[u8]> = lines()
        .chain(words)
        .filter(|part| dense(part).len() >= MIN_PART_BYTES)
        .collect();
    if parts.is_empty() {
        parts.push(key.trim_ascii());
    }
    parts.into_iter().any(|part| {
        holds(&written, &dense(part))
            || holds(&small, hex_text(part).as_bytes())
            || (0..3).any(|before| holds(&written, &base64(part, before)))
    })
}
