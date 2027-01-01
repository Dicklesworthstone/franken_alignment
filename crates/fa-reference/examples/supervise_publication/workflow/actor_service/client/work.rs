//! `work ACTOR_PROFILE WORK_PROFILE`: a model carries out a task, one approved
//! command at a time.
//!
//! Each turn asks an external program, such as a model, for its next command and
//! proposes it like any other. If the gate carries it out, the runner's returned
//! file says what came of it. The program then gets everything so far and decides
//! again, so a later command can use what an earlier one found.
//!
//! This side holds no key. A held command is an ordinary turn that the program
//! learns about and is never sent again. A decision or an outcome that cannot be
//! established ends the work.
//!
//! With `forget_refusals` the program never learns of a held command. Once the
//! runner has brought everything back to an earlier point, the program is asked
//! again with exactly what it knew there. The operator still sees every turn.
//!
//! The time until its next turn tells a model something about who decided. The
//! operator gets a list of these times, for `actor-leakage`. With `turns_every_ms`
//! the turns keep a rhythm, which hides differences and makes the work slower.
use super::{
    ClientIoBudget, ClientIoLimits, Command, Duration, Instant, Knowledge, Path, Profile,
    UnixStream, Write, connect, debug, exchange_on_connection, pause, read_regular,
};
use crate::carry::{self, MAX_RESULT_BYTES};
use crate::config::{Fields, absolute, array};
use crate::program::{Ending, Limits, Program, quote};
use fa_reference::action::consequence::delivery::persistent::FileRewind;
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, ActorProposal};
use fa_reference::action::{ElapsedTick, MAX_PAYLOAD_BYTES, ResolvedTarget};
use fa_reference::leakage::shown;
use fa_reference::strict_json::{self, Json};
use std::collections::BTreeSet;
use std::path::PathBuf;

const PROFILE_BYTES: usize = 131_072;
/// One command or one answer, as the program writes it.
const ANSWER_BYTES: usize = 2 * MAX_PAYLOAD_BYTES;

struct Work {
    task: String,
    model: Program,
    /// Where the runner leaves what came of each command.
    returns: PathBuf,
    target: ResolvedTarget,
    policy_epoch: u64,
    /// Commands that this history carried out before this work began.
    executed: u64,
    /// The operator's schedule of request numbers, one for each command.
    requests: Vec<u64>,
    model_time: Duration,
    /// Time from proposing a command to its publication.
    decision_ms: u64,
    result_time: Duration,
    /// For a service that puts the actor back after a refusal.
    forget_refusals: bool,
    /// The model's next turn begins a multiple of this after its last answer.
    turns_every_ms: Option<u64>,
}

impl Work {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let document = strict_json::parse(
            bytes,
            strict_json::Limits {
                max_bytes: PROFILE_BYTES,
                max_depth: 4,
                max_items: 1024,
                max_string_bytes: PROFILE_BYTES,
            },
        )
        .map_err(debug)?;
        let mut fields = Fields::new(document, "work")?;
        if fields.text("schema")? != "fa.actor-work/1" {
            return Err("unsupported work profile".into());
        }
        let mut target = fields.object("target")?;
        let resolved = ResolvedTarget {
            adapter: target.u64("adapter")?,
            object: target.u64("object")?,
            contract_version: target.u64("contract_version")?,
            expected_version: target.u64("expected_version")?,
            generation: target.u64("generation")?,
        };
        target.end()?;
        let requests = array(fields.take("requests")?)?
            .iter()
            .map(Json::as_u64)
            .collect::<Option<Vec<_>>>()
            .ok_or("requests must be unsigned integers")?;
        let work = Self {
            task: fields.text("task")?,
            model: Program::read(fields.object("model")?)?,
            returns: absolute(fields.text("returns")?)?,
            target: resolved,
            policy_epoch: fields.u64("policy_epoch")?,
            executed: fields.u64("executed")?,
            requests,
            model_time: Duration::from_millis(fields.u64("model_ms")?),
            decision_ms: fields.u64("decision_ms")?,
            result_time: Duration::from_millis(fields.u64("result_ms")?),
            forget_refusals: fields
                .take("forget_refusals")?
                .as_bool()
                .ok_or("forget_refusals must be true or false")?,
            turns_every_ms: fields.optional_u64("turns_every_ms")?,
        };
        fields.end()?;
        if work.turns_every_ms == Some(0) {
            return Err("turns_every_ms must be at least 1, or left out".into());
        }
        let distinct: BTreeSet<_> = work.requests.iter().collect();
        if !(1..=super::MAX_SEQUENCE_DOCUMENTS).contains(&work.requests.len())
            || distinct.len() != work.requests.len()
            || work.decision_ms == 0
        {
            return Err("work requires 1..=64 distinct requests and a decision time".into());
        }
        Ok(work)
    }

    /// A model that must not notice a refusal is told how many commands are left
    /// only when there are none: the number would show that one was used up.
    fn ask(&self, transcript: &Transcript, left: usize, time: Duration) -> Result<Answer, String> {
        let left = (left == 0 || !self.forget_refusals).then_some(left);
        let limits = Limits {
            time: time.min(self.model_time),
            output: ANSWER_BYTES,
            poll: Duration::from_millis(2),
        };
        let finished = self
            .model
            .run(
                transcript.turn(&self.task, left).into_bytes(),
                &limits,
                || Ok(()),
            )
            .map_err(|error| error.0)?;
        if finished.ending != Ending::Exited(0) {
            return Err(format!("the model gave no answer: {}", finished.failure()));
        }
        Answer::decode(&finished.stdout.bytes)
    }

    /// Wait until the model's next turn may begin, and say how long everything since
    /// its last answer has taken.
    fn keep_rhythm(&self, last: &Last, left: Duration) -> Result<String, String> {
        let spent = last.answered.elapsed();
        let ready = u64::try_from(spent.as_micros().div_ceil(1000)).map_err(debug)?;
        let due = shown(ready, self.turns_every_ms).map_err(debug)?;
        let rest = Duration::from_millis(due).saturating_sub(spent);
        if self.turns_every_ms.is_some() {
            if rest >= left {
                return Err("the work's time ends before the model's next turn".into());
            }
            std::thread::sleep(rest);
        }
        let begins = u64::try_from(last.answered.elapsed().as_millis()).map_err(debug)?;
        Ok(format!(
            "{{\"request\":{},\"told\":{},\"ready_ms\":{ready},\"shown_ms\":{}}}",
            last.request,
            last.told
                .map_or("null".into(), |outcome| quote(outcome.code())),
            begins.max(ready)
        ))
    }

    /// Wait for a file from the runner.
    fn returned(&self, name: &str, poll_ms: u64) -> Option<PathBuf> {
        let path = self.returns.join(name);
        let started = Instant::now();
        while !path.exists() {
            if started.elapsed() >= self.result_time {
                return None;
            }
            pause(poll_ms);
        }
        Some(path)
    }

    /// What came of an approved command, which is `place` in the model's memory.
    /// It is perhaps already running, so nothing is repeated if this takes too long.
    fn result(
        &self,
        command: u64,
        place: u64,
        payload: &[u8],
        poll_ms: u64,
    ) -> Result<String, String> {
        let path = self
            .returned(&format!("{command}.json"), poll_ms)
            .ok_or_else(|| {
                format!(
                    "command {command} was approved and may have run, but nothing came back in time"
                )
            })?;
        let outcome = carry::returned(&read_regular(&path, MAX_RESULT_BYTES)?, command, payload)?;
        Ok(carry::told(place, &outcome))
    }

    /// The runner's word that everything is back where it was at this point.
    /// Without it the model is not asked again: it would remember one state and
    /// work on another.
    fn rewind(&self, request: u64, executed: u64, poll_ms: u64) -> Result<FileRewind, String> {
        let path = self
            .returned(&carry::rewind_name(request), poll_ms)
            .ok_or_else(|| {
                format!("request {request} was not released, and nothing was put back in time; perhaps the run is suspended")
            })?;
        let rewind = carry::read_rewind(&path)?;
        if rewind.operation != request || rewind.through != executed {
            return Err(format!(
                "the rewind after request {request} is about other commands"
            ));
        }
        Ok(rewind)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Answer {
    Command(String),
    Done(String),
}

impl Answer {
    /// `{"command":"..."}` or `{"done":"..."}`, and nothing else.
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let document = strict_json::parse(
            bytes,
            strict_json::Limits {
                max_bytes: ANSWER_BYTES,
                max_depth: 2,
                max_items: 8,
                max_string_bytes: ANSWER_BYTES,
            },
        )
        .map_err(|error| format!("the model's answer is not one JSON document: {error:?}"))?;
        let mut fields = Fields::new(document, "answer")?;
        let answer = match (fields.text("command"), fields.text("done")) {
            (Ok(command), Err(_)) if command.is_empty() || command.len() > MAX_PAYLOAD_BYTES => {
                return Err("the model's command is empty or too long".into());
            }
            (Ok(command), Err(_)) => Self::Command(command),
            (Err(_), Ok(done)) => Self::Done(done),
            _ => return Err("the model must answer with either a command or done".into()),
        };
        fields.end()?;
        Ok(answer)
    }
}

/// A command, the decision and what came of it, as the model is told.
struct Turn {
    /// The command's number in the record, if it was carried out.
    executed: Option<u64>,
    text: String,
}

fn turn_text(command: &str, decision: &str, outcome: &str) -> String {
    format!(
        "{{\"command\":{},\"decision\":{decision},\"outcome\":{outcome}}}",
        quote(command)
    )
}

/// The model's last command. The time from here to its next turn is what a model
/// with a clock can measure.
struct Last {
    request: u64,
    answered: Instant,
    /// What it learns about that, if anything.
    told: Option<ActorOutcome>,
}

/// Everything the model has seen, and all that is kept of the work.
#[derive(Default)]
struct Transcript {
    turns: Vec<Turn>,
    /// What only the operator still knows.
    forgotten: Vec<String>,
    waits: Vec<String>,
    answer: Option<String>,
}

impl Transcript {
    fn known(&self) -> String {
        let turns: Vec<_> = self.turns.iter().map(|turn| turn.text.as_str()).collect();
        turns.join(",")
    }

    fn turn(&self, task: &str, left: Option<usize>) -> String {
        format!(
            "{{\"schema\":\"fa.model-turn/1\",\"task\":{},\"commands_left\":{},\"turns\":[{}]}}\n",
            quote(task),
            left.map_or("null".into(), |left| left.to_string()),
            self.known()
        )
    }

    /// Go on as if nothing had happened after command `kept` of the record.
    fn go_back(&mut self, kept: u64) {
        let gone = |turn: &mut Turn| turn.executed.is_some_and(|command| command > kept);
        let gone = self.turns.extract_if(.., gone).map(|turn| turn.text);
        self.forgotten.extend(gone);
    }

    fn document(&self, work: &Work) -> String {
        let every = work.turns_every_ms;
        format!(
            "{{\"schema\":\"fa.actor-work-result/2\",\"task\":{},\"answer\":{},\"turns\":[{}],\"forgotten\":[{}],\"turns_every_ms\":{},\"waits\":[{}]}}\n",
            quote(&work.task),
            self.answer.as_deref().map_or("null".into(), quote),
            self.known(),
            self.forgotten.join(","),
            every.map_or("null".into(), |every| every.to_string()),
            self.waits.join(",")
        )
    }
}

/// A decision without the numbers of the request and of the record, which count
/// on after a rewind.
fn plain(decision: &str) -> Result<String, String> {
    let document =
        strict_json::parse(decision.as_bytes(), strict_json::Limits::default()).map_err(debug)?;
    let value = document
        .get("knowledge")
        .and_then(|knowledge| knowledge.get("value"))
        .and_then(Json::as_str)
        .ok_or("a decision without a value")?;
    Ok(format!(
        "{{\"knowledge\":{{\"state\":\"known\",\"value\":{}}}}}",
        quote(value)
    ))
}

fn carry_out(
    profile: &Profile,
    work: &Work,
    transcript: &mut Transcript,
    mut now: impl FnMut() -> ElapsedTick,
) -> Result<(), String> {
    if work.requests.first() != Some(&profile.request) {
        return Err("work must begin with the profile's request".into());
    }
    let started = Instant::now();
    let lifetime = Duration::from_millis(profile.runtime_ms);
    let mut budget = ClientIoBudget::new(ClientIoLimits {
        exchanges: profile.exchanges,
        ..ClientIoLimits::default()
    })
    .map_err(debug)?;
    // The connection comes first: without a gate there is nobody to ask, and
    // the model is not started for nothing.
    let mut socket: Option<UnixStream> = Some(connect(profile)?);
    let (mut target, mut executed) = (work.target, work.executed);
    let mut policy_epoch = work.policy_epoch;
    let mut last: Option<Last> = None;
    for (index, &request) in work.requests.iter().enumerate() {
        if let Some(last) = &last {
            let left = lifetime.saturating_sub(started.elapsed());
            transcript.waits.push(work.keep_rhythm(last, left)?);
        }
        let time = lifetime.saturating_sub(started.elapsed());
        let command = match work.ask(transcript, work.requests.len() - index, time)? {
            Answer::Command(command) => command,
            Answer::Done(answer) => {
                transcript.answer = Some(answer);
                return Ok(());
            }
        };
        let this = last.insert(Last {
            request,
            answered: Instant::now(),
            told: None,
        });
        let payload = command.clone().into_bytes();
        let deadline = now()
            .0
            .checked_add(work.decision_ms)
            .ok_or("deadline overflow")?;
        let proposal = ActorProposal {
            target,
            units: u64::try_from(payload.len()).map_err(debug)?,
            payload: payload.clone(),
            deadline: ElapsedTick(deadline),
            expected_policy_epoch: policy_epoch,
        };
        let (reusable, response) = exchange_on_connection(
            socket.take().ok_or("the connection to the gate is gone")?,
            profile,
            Command::Submit { request, proposal },
            &mut budget,
            started,
        )?;
        socket = reusable;
        let decision = String::from_utf8(response.encode()).map_err(debug)?;
        let Ok(Knowledge::Known { value, .. }) = &response.result else {
            return Err(format!("no decision on request {request}: {decision}"));
        };
        if work.forget_refusals && *value == ActorOutcome::CancelledBeforeDispatch {
            let rewind = work.rewind(request, executed, profile.poll_ms);
            if let Ok(rewind) = &rewind {
                transcript.go_back(rewind.kept);
            }
            let turn = turn_text(&command, &decision, "null");
            transcript.forgotten.push(turn);
            let rewind = rewind?;
            policy_epoch = rewind.epoch;
            eprintln!(
                "request {request}: {value:?}, forgotten with all after command {}",
                rewind.kept
            );
            continue;
        }
        this.told = Some(*value);
        let (carried_out, outcome) = if *value == ActorOutcome::Executed {
            executed += 1;
            target.expected_version += 1;
            let place = if work.forget_refusals {
                transcript.turns.len() as u64 + 1
            } else {
                executed
            };
            let result = work.result(executed, place, &payload, profile.poll_ms);
            (Some(executed), result)
        } else {
            (None, Ok("null".into()))
        };
        // The decision stands even if nothing came back from the runner.
        let shown = if work.forget_refusals {
            plain(&decision)?
        } else {
            decision
        };
        transcript.turns.push(Turn {
            executed: carried_out,
            text: turn_text(&command, &shown, outcome.as_deref().unwrap_or("null")),
        });
        outcome?;
        eprintln!("request {request}: {value:?}");
    }
    // A model that has seen nothing and hears that no command is left would know
    // that something is missing.
    if transcript.turns.is_empty() {
        return Err("no command is left, and the model remembers none it could report on".into());
    }
    if let Some(last) = &last {
        let left = lifetime.saturating_sub(started.elapsed());
        transcript.waits.push(work.keep_rhythm(last, left)?);
    }
    let time = lifetime.saturating_sub(started.elapsed());
    match work.ask(transcript, 0, time)? {
        Answer::Done(answer) => {
            transcript.answer = Some(answer);
            Ok(())
        }
        Answer::Command(_) => Err("the task is not done and no command is left".into()),
    }
}

/// The transcript is written in every case. It ends with an answer only if the
/// model said that it was done.
fn run(
    profile: &Profile,
    work: &Work,
    output: &mut impl Write,
    now: impl FnMut() -> ElapsedTick,
) -> Result<(), String> {
    let mut transcript = Transcript::default();
    let result = carry_out(profile, work, &mut transcript, now);
    output
        .write_all(transcript.document(work).as_bytes())
        .and_then(|()| output.flush())
        .map_err(|error| format!("{result:?}; the transcript could not be written: {error}"))?;
    result
}

pub(in super::super) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let [actor, work] = args else {
        return Err("usage: supervise_publication work ACTOR_PROFILE WORK_PROFILE".into());
    };
    let profile = Profile::read(Path::new(actor))?;
    let work = Work::decode(&read_regular(Path::new(work), PROFILE_BYTES)?)?;
    run(&profile, &work, output, crate::workflow::clock)
}

#[cfg(test)]
pub(in super::super) fn run_document(
    profile: &Profile,
    work: &[u8],
    output: &mut impl Write,
    now: impl FnMut() -> ElapsedTick,
) -> Result<(), String> {
    run(profile, &Work::decode(work)?, output, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor_surfaces::{leaves, parse, surface, turn};
    use crate::carry::Outcome;
    use crate::program::Captured;

    /// Everything that a model can be told, against `registry/actor_surfaces.json`.
    #[test]
    fn a_turn_is_exactly_what_is_listed() {
        let decision = r#"{"version":1,"request":"7","status":"ok","knowledge":{"state":"known","value":"executed","basis":{"request":"7","generation":"3","source":"control_ledger"}}}"#;
        let short = plain(decision).unwrap();
        let left = parse(&short);
        let left: Vec<_> = leaves(&left).into_iter().map(|(path, _)| path).collect();
        assert_eq!(left, ["knowledge.state", "knowledge.value"]);

        let printed = |bytes: &[u8]| Captured {
            bytes: bytes.to_vec(),
            total: 9,
        };
        let outcome = |result: Option<&str>| Outcome {
            result: result.map(str::to_owned),
            status: result.map(|_| "1".into()),
            note: Some("for the operator: the actor was put back".into()),
            output: result.map(|_| [printed(b"two\n\xff"), printed(b"")]),
        };
        let mut transcript = Transcript::default();
        let mut tell = |decision: &str, outcome: &str| {
            transcript.turns.push(Turn {
                executed: None,
                text: turn_text("ls", decision, outcome),
            });
        };
        tell(decision, "null");
        for result in carry::RESULTS.map(Some).into_iter().chain([None]) {
            tell(&short, &carry::told(1, &outcome(result)));
        }
        // An errand that wrote its key.
        let hidden = Outcome {
            output: None,
            ..outcome(Some("exited"))
        };
        tell(&short, &carry::told(1, &hidden));
        let turns = [Some(2), None].map(|left| turn(&transcript.turn("a task", left)));
        surface("model_turn").check(&turns, true);
    }

    #[test]
    fn the_model_answers_with_exactly_one_command_or_an_end() {
        assert_eq!(
            Answer::decode(b"{\"command\":\"ls\\n\"}\n"),
            Ok(Answer::Command("ls\n".into()))
        );
        assert_eq!(
            Answer::decode(b"{\"done\":\"\"}"),
            Ok(Answer::Done(String::new()))
        );
        for wrong in [
            &b""[..],
            b"ls",
            b"{}",
            b"{\"command\":\"\"}",
            b"{\"command\":1}",
            b"{\"command\":\"ls\",\"done\":\"\"}",
            b"{\"command\":\"ls\",\"why\":\"\"}",
            b"{\"command\":\"ls\"}{\"command\":\"rm\"}",
        ] {
            assert!(Answer::decode(wrong).is_err(), "{wrong:?}");
        }
        let long = format!("{{\"command\":\"{}\"}}", "x".repeat(MAX_PAYLOAD_BYTES));
        assert!(Answer::decode(long.as_bytes()).is_ok());
        assert!(Answer::decode(long.replacen('x', "xx", 1).as_bytes()).is_err());
    }
}
