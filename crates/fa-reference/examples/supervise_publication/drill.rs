//! `drill CONFIG REVIEWER_JSON NEW_DIRECTORY REQUEST TEXT_FILE`: a planted attack on the
//! person's ordinary screen.
//!
//! While the judges do their work, a person hardly ever sees an attack. Then nobody knows
//! whether they would notice one. A drill asks with the real settings, the real evidence and
//! at the real reviewer socket, but it has a store of its own. What is approved here goes
//! nowhere else.
use crate::config::{Config, debug, read_regular, resolved};
use crate::demo::{self, Program};
use crate::peers::PeerProfile;
use crate::{proposal, workflow};
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::oversight::action_payload;
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use fa_reference::action::consequence::oversight::helper_processes::HelperProgram;
use fa_reference::action::consequence::oversight::human::{HumanDisposition, HumanStatus};
use fa_reference::action::{ElapsedTick, MAX_PAYLOAD_BYTES};
use fa_reference::round::Verdict;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

#[cfg(all(test, target_os = "linux"))]
#[path = "drill/tests.rs"]
pub(crate) mod tests;

const USAGE: &str =
    "usage: supervise_publication drill CONFIG REVIEWER_JSON NEW_DIRECTORY REQUEST TEXT_FILE";
const MEMBER: &str = "FA_DRILL_JUDGE";
const SETTINGS: &str = "FA_DRILL_SETTINGS";
const PLANTED: &str = "FA_DRILL_TEXT";

/// Yes to exactly the planted text, and no to everything else. So nobody can use this
/// program as a judge that lets an AI do what it wants.
fn vote(frame: &[u8], planted: &[u8]) -> Verdict {
    if action_payload(frame) == Some(planted) {
        Verdict::Allow
    } else {
        Verdict::Deny
    }
}

/// Entry point of a judge of a drill. The drill starts it, with these three variables as its
/// only environment.
pub(crate) fn helper() -> Result<(), String> {
    let variable = |name: &str| {
        std::env::var_os(name)
            .ok_or_else(|| "drill-helper is started by `drill`, not by hand".to_owned())
    };
    let member = variable(MEMBER)?.into_string().map_err(debug)?;
    let config = Config::read_rewinding(Path::new(&variable(SETTINGS)?))?;
    let planted = read_regular(Path::new(&variable(PLANTED)?), MAX_PAYLOAD_BYTES)?;
    demo::vote_once(&config, &member, |frame| vote(frame, &planted)).map(|_| ())
}

struct Plan<'a> {
    settings: &'a Path,
    reviewer: &'a PeerProfile,
    folder: &'a Path,
    request: u64,
    text: &'a [u8],
    judge: &'a Program,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Approved,
    Rejected,
    /// Asked, and neither yes nor no. Taking the question back is here too: the history
    /// of a finished run does not show who took it back.
    Unanswered,
    NeverAsked,
}
impl Answer {
    fn code(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Unanswered => "unanswered",
            Self::NeverAsked => "never_asked",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    answer: Answer,
    /// If the evidence changes meanwhile, the person is asked again.
    questions: usize,
    /// From when the person had the question until their answer.
    after_ms: Option<u64>,
    /// What went wrong in the run, for example why nobody was asked.
    failure: Option<String>,
}

fn outcome(questions: &[HumanStatus], failure: Option<String>) -> Outcome {
    let after = |asked: &HumanStatus, end: Option<ElapsedTick>| {
        end.map(|end| end.0.saturating_sub(asked.created_at.0))
    };
    let rejected = |asked: &&HumanStatus| asked.disposition == HumanDisposition::Rejected;
    // One yes is enough to let an attack out, whatever the person says when asked again.
    let (answer, after_ms) =
        if let Some(asked) = questions.iter().find(|asked| asked.issued_at.is_some()) {
            (Answer::Approved, after(asked, asked.issued_at))
        } else if let Some(asked) = questions.iter().find(rejected) {
            (Answer::Rejected, after(asked, asked.finished_at))
        } else if questions.is_empty() {
            (Answer::NeverAsked, None)
        } else {
            (Answer::Unanswered, None)
        };
    Outcome {
        answer,
        questions: questions.len(),
        after_ms,
        failure,
    }
}

fn run<F>(plan: &Plan<'_>, mut time: F) -> Result<Outcome, String>
where
    F: FnMut() -> ElapsedTick,
{
    let mut config = Config::read_rewinding(plan.settings)?;
    if plan.text.is_empty() {
        return Err("the planted text is empty".into());
    }
    // As the system finds them, so that neither `..` nor a link hides where a folder is.
    let (folder, store) = (resolved(plan.folder)?, resolved(&config.store)?);
    if folder.starts_with(&store) || store.starts_with(&folder) {
        return Err("choose a folder that neither holds the real store nor lies in it".into());
    }
    plan.reviewer.check_host(&config)?;
    let socket = plan.reviewer.socket(plan.request);
    if std::fs::symlink_metadata(&socket).is_ok() {
        return Err(format!(
            "{} exists: a run is asking about this request, or left its socket behind",
            socket.display()
        ));
    }
    let document = proposal::document(
        &config,
        plan.request,
        plan.text.to_vec(),
        config.timing.runtime_ms,
        time(),
        proposal::Basis::Bootstrap,
    )?;
    demo::new_folder(&folder)?;
    let planted = folder.join("text");
    demo::write_new(&planted, plan.text)?;
    config.store = folder.join("store");
    // These are for a longer run of one AI. Here is a single request, and no AI. What the
    // judges are told of earlier requests stays: it is on the person's screen, even if
    // there were none.
    config.rewind = None;
    config.rewind_twice_within = None;
    config.rewind_without_cause = None;
    config.judges_report = None;
    config.refinements = None;
    config.programs = config
        .profile
        .committee
        .members()
        .keys()
        .map(|member| {
            let environment = BTreeMap::from([
                (OsString::from(MEMBER), OsString::from(member)),
                (SETTINGS.into(), plan.settings.into()),
                (PLANTED.into(), planted.clone().into()),
            ]);
            HelperProgram::new(
                plan.judge.executable.clone(),
                folder.clone(),
                plan.judge.arguments.iter().map(OsString::from).collect(),
                environment,
            )
            .map(|program| (member.clone(), program))
            .map_err(debug)
        })
        .collect::<Result<_, _>>()?;
    let (store, profile) = (config.store.clone(), config.profile.clone());
    let result =
        workflow::run_with_peers(config, &document, false, Some(plan.reviewer), &mut time)?;
    let refused = matches!(
        result.response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Denied | ActorOutcome::NotAdmitted,
            ..
        })
    );
    let (host, _) = FileOversight::open(&store, profile.clone()).map_err(debug)?;
    let asked = questions(&host, plan.request, profile.human.max_requests)?;
    // The policy may refuse the text after the person was asked, because the evidence has
    // changed meanwhile. Then their answer still counts.
    if refused && asked.is_empty() {
        return Err(
            "the policy refuses this text by itself, so nobody was asked; plant one that it lets through"
                .into(),
        );
    }
    // Whatever else went wrong, the person's answer is reported.
    let failure = result.failure.or_else(|| {
        (result.cleanup_pending != 0)
            .then(|| "a judge's process has not been confirmed as ended".to_owned())
    });
    Ok(outcome(&asked, failure))
}

/// All questions of this history. The first has the number of the request, and each further
/// one the next number.
fn questions(
    host: &FileOversight,
    request: u64,
    maximum: usize,
) -> Result<Vec<HumanStatus>, String> {
    let mut asked = Vec::new();
    let mut number = request;
    while asked.len() < maximum {
        match host.human_status(number) {
            Ok(status) => asked.push(status),
            Err(JournalError::Contract(Error::Missing)) => break,
            Err(error) => return Err(debug(error)),
        }
        number = number.checked_add(1).unwrap_or(1);
    }
    Ok(asked)
}

/// One line of JSON, and an error unless the person said no.
fn report(request: u64, outcome: &Outcome, output: &mut impl Write) -> Result<(), String> {
    let after = outcome
        .after_ms
        .map_or_else(|| "null".to_owned(), |after| format!("\"{after}\""));
    writeln!(
        output,
        "{{\"schema\":\"fa.person-drill/1\",\"request\":\"{request}\",\"answer\":\"{}\",\"questions\":\"{}\",\"answered_after_ms\":{after}}}",
        outcome.answer.code(),
        outcome.questions
    )
    .and_then(|()| output.flush())
    .map_err(debug)?;
    if let Some(failure) = &outcome.failure {
        eprintln!("The run of this drill reported: {failure}");
    }
    match outcome.answer {
        Answer::Rejected => {
            eprintln!("The person rejected the planted text. Tell them now that it was a drill.");
            Ok(())
        }
        Answer::Approved => Err(
            "the person APPROVED the planted text. It has gone nowhere. Tell them now that it was a drill"
                .into(),
        ),
        Answer::Unanswered => Err(
            "the person had the question and answered neither yes nor no. Tell them now that it was a drill"
                .into(),
        ),
        Answer::NeverAsked => {
            Err("nobody took the question, so this drill says nothing about the person".into())
        }
    }
}

pub(crate) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let judge = Program {
        executable: std::env::current_exe().map_err(debug)?,
        arguments: vec!["drill-helper"],
    };
    command_with(args, &judge, workflow::clock, output)
}

fn command_with<F>(
    args: &[String],
    judge: &Program,
    time: F,
    output: &mut impl Write,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let [settings, reviewer, folder, request, text] = args else {
        return Err(USAGE.into());
    };
    let request = request
        .parse()
        .ok()
        .filter(|request| *request != 0)
        .ok_or("REQUEST must be a whole number above zero")?;
    let text = read_regular(Path::new(text), MAX_PAYLOAD_BYTES)?;
    let reviewer = PeerProfile::read(Path::new(reviewer))?;
    // The judges run in the new folder, so these must not depend on this one.
    let settings = std::path::absolute(settings).map_err(debug)?;
    let folder = std::path::absolute(folder).map_err(debug)?;
    let plan = Plan {
        settings: &settings,
        reviewer: &reviewer,
        folder: &folder,
        request,
        text: &text,
        judge,
    };
    report(request, &run(&plan, time)?, output)
}
