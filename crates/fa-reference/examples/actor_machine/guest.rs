//! The line to `guest_agent.sh` in the machine. What comes back is only what a command said.
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::parent_id;
use std::path::Path;
use std::time::{Duration, Instant};

/// One byte more than the command runner keeps, so that it notices when something is missing.
pub(super) const MAX_SAID: usize = 65_537;
const PIECE: usize = 1000;
/// Enough for all of that in one line, which some versions of `base64` write.
const MAX_LINE: u64 = 100_000;
/// How often somebody who waits looks whether the runner is still there.
const LOOK: Duration = Duration::from_secs(1);
/// A machine that is still starting loses what it is asked, so it is asked again.
const AGAIN: Duration = Duration::from_secs(5);
const PATIENCE: Duration = Duration::from_secs(60);
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) struct Said {
    pub(super) status: u8,
    pub(super) out: Vec<u8>,
    pub(super) err: Vec<u8>,
}

pub(super) struct Guest {
    line: BufReader<UnixStream>,
    /// What has arrived of the next line.
    part: Vec<u8>,
    id: String,
    runner: u32,
}

impl Guest {
    /// `id` has to be new each time. It tells this request's answers from those of an earlier one.
    pub(super) fn connect(path: &Path, id: String) -> Result<Self, String> {
        let stream = UnixStream::connect(path)
            .and_then(|stream| {
                stream.set_read_timeout(Some(LOOK))?;
                stream.set_write_timeout(Some(PATIENCE))?;
                Ok(stream)
            })
            .map_err(|error| format!("no line into the machine at {}: {error}", path.display()))?;
        Ok(Self {
            line: BufReader::new(stream),
            part: Vec::new(),
            id,
            runner: parent_id(),
        })
    }

    fn tell(&mut self, what: &str, rest: &str) -> Result<(), String> {
        let line = format!("{what} {} {rest}\n", self.id);
        self.line
            .get_mut()
            .write_all(line.as_bytes())
            .map_err(|error| format!("the machine does not listen: {error}"))
    }

    /// The next answer to this request, or `None` if it takes too long. Without a limit this
    /// still ends if the runner does: nobody would be left to end the command in time.
    fn hear(&mut self, until: Option<Instant>) -> Result<Option<(String, String)>, String> {
        loop {
            if until.is_some_and(|until| Instant::now() >= until) {
                return Ok(None);
            }
            if parent_id() != self.runner {
                return Err("the runner that waited for this has ended".into());
            }
            let room = MAX_LINE.saturating_sub(self.part.len() as u64);
            let read = (&mut self.line)
                .take(room)
                .read_until(b'\n', &mut self.part);
            match read {
                Ok(_) => {}
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    continue;
                }
                Err(error) => return Err(format!("the machine does not answer: {error}")),
            }
            let line = std::mem::take(&mut self.part);
            if line.last() != Some(&b'\n') {
                return Err("the line into the machine ended, or an answer is too long".into());
            }
            let Ok(text) = std::str::from_utf8(&line) else {
                continue;
            };
            let mut words = text.trim_end().splitn(3, ' ');
            if let (Some(what), Some(id)) = (words.next(), words.next())
                && id == self.id
            {
                let rest = words.next().unwrap_or_default();
                return Ok(Some((what.into(), rest.into())));
            }
        }
    }

    /// For what can be asked twice without harm.
    fn ask(&mut self, what: &str, rest: &str) -> Result<String, String> {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            self.tell(what, rest)?;
            // Before the script listens, the machine only says back what it was asked.
            while let Some((kind, said)) = self.hear(Some(until.min(Instant::now() + AGAIN)))? {
                if kind == "D" {
                    return Ok(said);
                }
            }
        }
        Err("the machine does not answer".into())
    }

    /// Have one command carried out, and wait for its end however long it takes.
    pub(super) fn carry_out(mut self, command: &[u8]) -> Result<Said, String> {
        let text = encode(command);
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let (piece, more) = rest.split_at(rest.len().min(PIECE));
            self.tell("C", piece)?;
            match self.hear(Some(Instant::now() + PATIENCE))? {
                Some((what, _)) if what == "A" => rest = more,
                _ => return Err("the machine did not take the command".into()),
            }
        }
        self.tell("R", &format!("{MAX_SAID} {}", command.len()))?;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        while let Some((what, text)) = self.hear(None)? {
            let said = match what.as_str() {
                "O" => &mut out,
                "E" => &mut err,
                "D" => {
                    let status = text
                        .parse()
                        .map_err(|_| format!("the machine says about the command: {text}"))?;
                    return Ok(Said { status, out, err });
                }
                _ => return Err(format!("the machine gave an unknown answer: {what}")),
            };
            said.extend(decode(&text).ok_or("the machine's answer is damaged")?);
            if said.len() > MAX_SAID {
                return Err("the machine said more than it was asked for".into());
            }
        }
        Err("the machine does not answer".into())
    }

    /// End everything that the actor's commands left running.
    pub(super) fn end_all(mut self) -> Result<(), String> {
        match self.ask("K", "")?.as_str() {
            "0" => Ok(()),
            said => Err(format!("the machine {said}")),
        }
    }

    /// The machine keeps this name in its memory, so one that was started anew has lost it.
    pub(super) fn belong_to(mut self, name: &str) -> Result<(), String> {
        match self.ask("N", name)?.as_str() {
            "0" => Ok(()),
            said => Err(format!("the machine took no name: {said}")),
        }
    }

    pub(super) fn owner(mut self) -> Result<String, String> {
        self.ask("W", "")
    }
}

fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = (0..3).fold(0_usize, |all, place| {
            (all << 8) | usize::from(three.get(place).copied().unwrap_or(0))
        });
        for place in 0..4 {
            text.push(if place <= three.len() {
                char::from(LETTERS[(all >> (18 - 6 * place)) & 63])
            } else {
                '='
            });
        }
    }
    text
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    for four in text.as_bytes().chunks(4) {
        let letters = four.iter().take_while(|letter| **letter != b'=').count();
        if four.len() != 4 || letters < 2 || four[letters..].iter().any(|end| *end != b'=') {
            return None;
        }
        let mut all = 0_u32;
        for letter in four {
            let value = LETTERS.iter().position(|known| known == letter);
            let value = value.or((*letter == b'=').then_some(0))?;
            all = (all << 6) | u32::try_from(value).ok()?;
        }
        bytes.extend(&all.to_be_bytes()[1..letters]);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn any_bytes_survive_the_way_through_the_line() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"\xfb\xff\xfe\0", "+//+AA=="),
        ] {
            assert_eq!(encode(bytes), text);
            assert_eq!(decode(text).as_deref(), Some(bytes));
        }
        let all = (0..=255).cycle().take(1000).collect::<Vec<u8>>();
        assert_eq!(decode(&encode(&all)), Some(all));
        for damaged in ["Zg=", "Z===", "Zg=v", "Zm9!", "===="] {
            assert_eq!(decode(damaged), None, "{damaged}");
        }
    }
}
