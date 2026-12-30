//! The place where a person sits during a run: it says when the gate has a question, shows
//! it, and sends the answer. It holds no key and decides nothing.
use super::{ask, still_counts};
use crate::config::debug;
use crate::peers::{PeerProfile, SocketId};
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewClientProgress, ReviewerClient,
};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::{
    ReviewDecision, ReviewPacket,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// After an answer the request is normally over in a moment. If its socket is still there
/// after this time, the gate may ask again.
const AGAIN: Duration = Duration::from_secs(2);

/// Why a conversation ended without a confirmed answer.
#[derive(Debug)]
pub(crate) enum Broken {
    /// The gate has gone or hung up, or the answer came too late for it.
    Gate(String),
    /// Nobody can read or type here any more.
    Terminal(String),
}
impl Broken {
    pub(super) fn text(self) -> String {
        let (Self::Gate(why) | Self::Terminal(why)) = self;
        why
    }
}

/// One connection: wait for the question, get the person's answer, send it, and wait for
/// the receipt. `limit` is for the gate, before the question and again after the answer.
/// The person takes as long as it takes.
pub(crate) fn converse(
    mut client: ReviewerClient<UnixStream>,
    limit: Duration,
    poll_ms: u64,
    now: &dyn Fn() -> ElapsedTick,
    mut answer: impl FnMut(&ReviewPacket) -> Result<ReviewDecision, String>,
) -> Result<String, Broken> {
    let mut start = Instant::now();
    let mut presented = false;
    loop {
        if start.elapsed() >= limit {
            return Err(Broken::Gate(format!(
                "reviewer transport timed out; outcome_unknown={}",
                client.outcome_unknown()
            )));
        }
        let progress = client.step().map_err(|error| {
            Broken::Gate(format!(
                "reviewer transport: {error:?}; outcome_unknown={}",
                client.outcome_unknown()
            ))
        })?;
        match progress {
            ReviewClientProgress::NeedsDecision => {
                if presented {
                    return Err(Broken::Gate("duplicate decision prompt".into()));
                }
                let packet = client
                    .packet()
                    .ok_or_else(|| Broken::Gate("missing fully decoded review packet".into()))?;
                let decision = answer(packet).map_err(Broken::Terminal)?;
                if !still_counts(decision, packet, now()) {
                    return Err(Broken::Gate(
                        "the time to approve this is over; nothing was sent, and the request is cancelled"
                            .into(),
                    ));
                }
                client
                    .respond(decision)
                    .map_err(|error| Broken::Gate(debug(error)))?;
                presented = true;
                start = Instant::now();
            }
            ReviewClientProgress::Complete => {
                let receipt = client
                    .receipt()
                    .ok_or_else(|| Broken::Gate("missing exact acknowledgment".into()))?;
                return Ok(format!(
                    "Recorded reviewer decision: {:?}; journal revision {}. This is not a publication receipt.",
                    receipt.decision, receipt.revision
                ));
            }
            _ => std::thread::sleep(Duration::from_millis(poll_ms)),
        }
    }
}

/// What the person knows about the socket of one request.
#[derive(Clone, Copy)]
enum Told {
    /// That it is there. Enter takes the question.
    Open,
    /// They have talked to the gate, and it may ask again after this time.
    Talked(Instant),
    /// That nobody listens behind it.
    Dead,
}

/// Every question about these requests, until the input ends or `enough` says so. A yes
/// counts only for a limited time after the gate has shown the question. So the person is
/// told that it is there, and it is fetched when they press Enter. Meanwhile all sockets
/// are watched, so that a question nobody takes does not hide the next one.
pub(crate) fn attend<W: Write>(
    profile: &PeerProfile,
    requests: &BTreeSet<u64>,
    now: &dyn Fn() -> ElapsedTick,
    lines: &Receiver<Vec<u8>>,
    output: &mut W,
    mut enough: impl FnMut() -> bool,
) -> Result<(), String> {
    let mut known: BTreeMap<u64, (SocketId, Told)> = BTreeMap::new();
    while !enough() {
        for &request in requests {
            let Some(socket) = profile.open_socket(request)? else {
                if let Some((_, Told::Open)) = known.remove(&request) {
                    say(output, &format!("Request {request} is no longer open."))?;
                }
                continue;
            };
            let told = known
                .get(&request)
                .filter(|(before, _)| *before == socket)
                .map(|(_, told)| *told);
            // The first character rings the terminal's bell.
            let news = match told {
                None => format!(
                    "\x07Request {request}: the gate has a question. Press Enter to read it."
                ),
                Some(Told::Talked(until)) if Instant::now() >= until => format!(
                    "\x07Request {request} is still open, so the gate may ask again. Press Enter to wait for its question."
                ),
                Some(_) => continue,
            };
            say(output, &news)?;
            known.insert(request, (socket, Told::Open));
        }
        match lines.recv_timeout(Duration::from_millis(profile.poll_ms)) {
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return say(output, "The input has ended, so nobody can answer here.");
            }
        }
        let open = known
            .iter_mut()
            .find(|(_, (_, told))| matches!(told, Told::Open));
        let Some((&request, (_, told))) = open else {
            continue;
        };
        let Some(client) = profile.connect_client_if_open(request)? else {
            *told = Told::Dead;
            say(output, &format!("Request {request}: nobody is asking."))?;
            continue;
        };
        let limit = Duration::from_millis(profile.runtime_ms);
        let ended = converse(client, limit, profile.poll_ms, now, |packet| {
            let mut line = || Ok(lines.recv().ok());
            ask(packet, request, now(), &mut line, output)
        });
        match ended {
            Ok(receipt) => say(output, &receipt)?,
            Err(Broken::Gate(why)) => say(output, &format!("Request {request}: {why}"))?,
            Err(Broken::Terminal(why)) => return Err(why),
        }
        *told = Told::Talked(Instant::now() + AGAIN);
    }
    Ok(())
}
fn say<W: Write>(output: &mut W, text: &str) -> Result<(), String> {
    writeln!(output, "{text}")
        .and_then(|()| output.flush())
        .map_err(debug)
}

/// The requests named on the command line.
pub(crate) fn requests(names: &[String]) -> Result<BTreeSet<u64>, String> {
    let requests = names
        .iter()
        .map(|name| match name.parse() {
            Ok(request) if request != 0 => Ok(request),
            _ => Err(format!("{name:?} is not the number of a request")),
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if requests.is_empty() {
        return Err("waiting for questions needs the number of at least one request".into());
    }
    Ok(requests)
}

/// What is typed, line by line, read by a thread of its own, so that nobody has to choose
/// between waiting for a line and watching the gate. It ends with the input.
pub(crate) fn lines(input: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (tell, hear) = mpsc::sync_channel(16);
    std::thread::spawn(move || {
        let mut input = BufReader::new(input);
        loop {
            let line = match typed(&mut input) {
                Ok(Some(line)) => line,
                Ok(None) => return,
                Err(error) => {
                    eprintln!("The input cannot be read: {error}");
                    return;
                }
            };
            if tell.send(line).is_err() {
                return;
            }
        }
    });
    hear
}

/// One line without its end, or `None` at the end of the input. A line that is longer than
/// any answer is read to its end and comes back empty, which is no answer either.
pub(crate) fn typed<R: BufRead>(input: &mut R) -> io::Result<Option<Vec<u8>>> {
    let (mut line, mut long) = (Vec::new(), false);
    loop {
        line.clear();
        Read::take(&mut *input, 512).read_until(b'\n', &mut line)?;
        match line.pop() {
            Some(b'\n') => break,
            Some(_) => long = true,
            None => return Ok(None),
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(Some(if long { Vec::new() } else { line }))
}
