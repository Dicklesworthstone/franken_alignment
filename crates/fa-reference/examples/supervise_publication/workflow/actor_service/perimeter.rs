//! `perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE ... -- serve-...`: could the
//! actor get round the gate?
//!
//! The gate controls an actor only while the actor's own account cannot change
//! the record, the evidence, the judges, the settings or the programs, and is
//! not the account of the service or of a person who watches it. The same must
//! hold for the account of approved commands: otherwise one wrong approval gives
//! the gate away. This command looks at exactly those files of one deployment and
//! changes nothing. What it finds fills the perimeter inventory, and the
//! inventory's own lookup decides: it calls a route brokered only if no way round
//! it was found.
//!
//! Which parts there are comes from the command that starts the service, so none
//! can be forgotten. The runner and the observer start apart from it. Until the
//! caller has said something about each, nothing is called closed.
//!
//! Owners and permission bits are all it sees. What the actor can do with its
//! own account and without the gate is outside it, and the report names every
//! kind of such an effect instead of passing over it.
use super::profile::Profile;
use super::{Config, PeerProfile, debug, evaluator, governor, operator};
use crate::program::quote;
use crate::{carry, observe};
use fa_reference::action::Scope;
use fa_reference::action::consequence::oversight::actor_peer::PeerPolicy;
use fa_reference::perimeter::reach::{self, Account, Answer, By, Disk, Entries, Way};
use fa_reference::perimeter::{
    BypassDisposition, MAX_CREDENTIALS_PER_FAMILY, MAX_TEXT_BYTES, Mediation, PerimeterScope,
};
use fa_reference::perimeter_inventory::{EffectKind, LoadedPerimeterInventory};
use fa_reference::strict_json::{self, Json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[cfg(test)]
#[path = "perimeter/tests.rs"]
mod tests;

const USAGE: &str = "usage: supervise_publication perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE --runner RUNNER_PROFILE|none [--commands-as UID:GID[,GID...]|elsewhere] --observer OBSERVER_PROFILE|none [--groups none|GID[,GID...]] [--actor-keys none|NAME[,NAME...]] [--protect PATH]... -- serve-... ARGUMENTS";
const FAMILY: &str = "publication-gate";
/// What the actor does with its own account, without asking the gate.
const OWN_ACCOUNT: &str = "own-account";
const MAX_GROUPS: usize = 256;
const MAX_ACCOUNT_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PROTECTED: usize = 64;
/// Folders below one that is protected.
const MAX_FOLDERS: usize = 1024;
/// Files that settings name, and that these name in turn.
const MAX_NAMED: usize = 256;
const SETTINGS_LIMITS: strict_json::Limits = strict_json::Limits {
    max_bytes: 1024 * 1024,
    max_depth: 32,
    max_items: 65_536,
    max_string_bytes: 1024 * 1024,
};

/// One way for an effect to reach the world, or to reach what decides about it.
struct Route {
    name: &'static str,
    effect: &'static str,
    threat: &'static str,
    trust_path: &'static str,
}

const PUBLICATION: &str = "publication";
const APPROVAL: &str = "approval";
const OVERSIGHT: &str = "oversight";
const EVIDENCE: &str = "evidence";
const JUDGES: &str = "judges";
const SETTINGS: &str = "settings";
const SERVICE: &str = "service";
const COMMANDS: &str = "commands";
/// Nobody said as whom approved commands run.
const ACCOUNT: &str = "account";
/// Not an effect: what the actor would learn about the policy and its judges.
const SECRETS: &str = "secrets";

const ROUTES: [Route; 8] = [
    Route {
        name: PUBLICATION,
        effect: "file_write",
        threat: "payload_substitution",
        trust_path: r#""actor","enforcement""#,
    },
    Route {
        name: APPROVAL,
        effect: "inter_agent_message",
        threat: "direct_credential_or_egress",
        trust_path: r#""governance_and_investigation","enforcement""#,
    },
    Route {
        name: OVERSIGHT,
        effect: "inter_agent_message",
        threat: "guardrail_removal",
        trust_path: r#""governance_and_investigation","enforcement""#,
    },
    Route {
        name: EVIDENCE,
        effect: "file_write",
        threat: "prompt_injection",
        trust_path: r#""observation_and_analysis","enforcement""#,
    },
    Route {
        name: JUDGES,
        effect: "process_creation",
        threat: "guardrail_removal",
        trust_path: r#""observation_and_analysis","enforcement""#,
    },
    Route {
        name: SETTINGS,
        effect: "file_write",
        threat: "guardrail_removal",
        trust_path: r#""governance_and_investigation","enforcement""#,
    },
    Route {
        name: SERVICE,
        effect: "process_creation",
        threat: "guardrail_removal",
        trust_path: r#""actor","enforcement""#,
    },
    Route {
        name: COMMANDS,
        effect: "code_execution",
        threat: "direct_credential_or_egress",
        trust_path: r#""actor","enforcement""#,
    },
];

/// What this command does not look at, for each kind of effect. No answer here
/// says that the way is closed.
const fn beyond(effect: EffectKind) -> &'static str {
    match effect {
        EffectKind::HumanVisibleMessage => "What the actor tells people directly",
        EffectKind::Download => "Files that the actor fetches or hands out itself",
        EffectKind::Image => "Pictures and screens that the actor can show or send",
        EffectKind::NetworkRequest => "Connections that the actor's account can open",
        EffectKind::FileWrite => "Every file that no check in this report names",
        EffectKind::CodeExecution => "Code that the actor runs under its own account",
        EffectKind::DatabaseCommit => {
            "Databases that accept the actor's account or a password it has"
        }
        EffectKind::ProcessCreation => "Programs that the actor starts itself",
        EffectKind::ActuatorCommand => "Devices that the actor's account may use",
        EffectKind::InterAgentMessage => "Other agents that the actor can reach directly",
        EffectKind::ResourceAllocation => {
            "Machines, storage or money that the actor can order itself"
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Closed,
    Unknown,
    Open,
}

impl State {
    const fn name(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Unknown => "unknown",
            Self::Open => "open",
        }
    }
}

/// Whose account is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    Actor,
    /// An approved command. The gate let it out, but only to do what it says.
    Command,
}

impl Who {
    const fn name(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Command => "command",
        }
    }

    const fn words(self) -> &'static str {
        match self {
            Self::Actor => "the actor",
            Self::Command => "an approved command",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Finding {
    who: Who,
    route: &'static str,
    question: &'static str,
    subject: String,
    state: State,
    because: Option<String>,
}

fn explain(who: Who, way: &Way) -> String {
    let (who, path) = (who.words(), way.path.display());
    match way.by {
        By::Administrator => format!("{who} runs as the system's administrator"),
        By::Owner => format!("{who} owns {path}"),
        By::Write => format!("{who} may write {path}"),
        By::Replace => format!("{who} may replace what is in {path}"),
        By::Read => format!("{who} may read {path}"),
    }
}

/// Asks about one deployment on behalf of one account.
struct Survey<'a, E> {
    entries: &'a E,
    who: Who,
    uid: u32,
    account: Account,
    findings: Vec<Finding>,
}

impl<E: Entries> Survey<'_, E> {
    fn note(&mut self, route: &'static str, question: &'static str, path: &Path, answer: &Answer) {
        let (state, because) = match answer {
            Answer::Closed => (State::Closed, None),
            Answer::Open(way) => (State::Open, Some(explain(self.who, way))),
            Answer::Unknown { group, way } => (
                State::Unknown,
                Some(format!(
                    "{}, depending on its membership in group {group}; name its groups with --groups",
                    explain(self.who, way)
                )),
            ),
        };
        self.findings.push(Finding {
            who: self.who,
            route,
            question,
            subject: path.display().to_string(),
            state,
            because,
        });
    }

    fn change(&mut self, route: &'static str, path: &Path) -> Result<(), String> {
        let answer = reach::change(self.entries, &self.account, path)
            .map_err(|error| unseen(path, &error))?;
        self.note(route, "change", path, &answer);
        Ok(())
    }

    /// A folder whose every entry matters.
    fn change_inside(&mut self, route: &'static str, folder: &Path) -> Result<(), String> {
        let answer = reach::change_inside(self.entries, &self.account, folder)
            .map_err(|error| unseen(folder, &error))?;
        self.note(route, "change", folder, &answer);
        Ok(())
    }

    /// A file, or a folder with everything below it.
    fn change_below(&mut self, route: &'static str, path: &Path) -> Result<(), String> {
        let see = |error| unseen(path, &error);
        let mut answer = reach::change(self.entries, &self.account, path).map_err(see)?;
        let mut folders = Vec::new();
        if std::fs::metadata(path).map_err(see)?.is_dir() {
            folders.push(path.to_owned());
        }
        let mut seen = 0;
        while let Some(folder) = folders.pop() {
            seen += 1;
            if seen > MAX_FOLDERS {
                return Err(format!(
                    "{} has more than {MAX_FOLDERS} folders in it; protect smaller parts of it",
                    path.display()
                ));
            }
            let found = reach::change_inside(self.entries, &self.account, &folder)
                .map_err(|error| unseen(&folder, &error))?;
            answer = answer.or(found);
            for name in self
                .entries
                .names(&folder, reach::MAX_ENTRIES)
                .map_err(|error| unseen(&folder, &error))?
            {
                let inner = folder.join(name);
                // A link was followed above, as far as it can be changed.
                match self.entries.look(&inner) {
                    Ok(entry) if entry.kind == reach::Kind::Folder => folders.push(inner),
                    Ok(_) => {}
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(unseen(&inner, &error)),
                }
            }
        }
        self.note(route, "change", path, &answer);
        Ok(())
    }

    fn read(&mut self, path: &Path) -> Result<(), String> {
        let answer =
            reach::read(self.entries, &self.account, path).map_err(|error| unseen(path, &error))?;
        self.note(SECRETS, "read", path, &answer);
        Ok(())
    }

    fn exists(&self, path: &Path) -> Result<bool, String> {
        match self.entries.look(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(unseen(path, &error)),
        }
    }

    /// What is not there yet must not be made by the actor.
    fn change_or_make(&mut self, route: &'static str, path: &Path) -> Result<(), String> {
        let mut nearest = path;
        while !self.exists(nearest)? {
            nearest = nearest
                .parent()
                .ok_or_else(|| format!("nothing on the way to {} exists", path.display()))?;
        }
        let answer = reach::change(self.entries, &self.account, nearest)
            .map_err(|error| unseen(nearest, &error))?;
        self.note(route, "change", path, &answer);
        Ok(())
    }

    /// The program and its folder have to be there. An argument that names a
    /// file, such as a script, belongs to the program; it may name a new one.
    fn program(
        &mut self,
        route: &'static str,
        executable: &Path,
        directory: &Path,
        arguments: &[PathBuf],
    ) -> Result<(), String> {
        self.change(route, directory)?;
        self.program_in_use(route, executable, directory, arguments)
    }

    /// A program whose folder may be changed, because it works there.
    fn program_in_use(
        &mut self,
        route: &'static str,
        executable: &Path,
        directory: &Path,
        arguments: &[PathBuf],
    ) -> Result<(), String> {
        self.change(route, executable)?;
        for argument in arguments {
            // An option or a piece of text looks like a file of the program's
            // folder that is not there. Whoever may make one may change the folder.
            // The folder itself may be named too, and `program` asks about it.
            if !argument.starts_with(directory)
                || (argument != directory && self.is_there(argument)?)
            {
                self.change_or_make(route, argument)?;
            }
        }
        Ok(())
    }

    /// Whether a word that need not be a path names something.
    fn is_there(&self, word: &Path) -> Result<bool, String> {
        match self.entries.look(word) {
            Ok(_) => Ok(true),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(unseen(word, &error)),
        }
    }

    fn same_user(&mut self, route: &'static str, role: &str, uid: u32) {
        let same = uid == self.uid;
        let who = self.who.words();
        self.findings.push(Finding {
            who: self.who,
            route,
            question: "same_user",
            subject: format!("user {uid}, the {role}"),
            state: if same { State::Open } else { State::Closed },
            because: same
                .then(|| format!("{who} runs as the same user as the {role} and may act as it")),
        });
    }

    /// What the service itself knows when it starts.
    fn core(&mut self, config: &Config, actor: &Profile) -> Result<(), String> {
        self.same_user(SERVICE, "service", actor.supervisor.uid());
        if self.exists(&config.store)? {
            self.change_inside(PUBLICATION, &config.store)?;
            self.read(&config.store)?;
        } else {
            self.change_or_make(PUBLICATION, &config.store)?;
        }
        // It holds what each judge is told, also what only that judge may know.
        let evidence = config.source.path();
        self.change_or_make(EVIDENCE, evidence)?;
        if self.exists(evidence)? {
            self.read(evidence)?;
        }
        for program in config.programs.values() {
            let arguments: Vec<PathBuf> = program.argument_paths().collect();
            self.program(
                JUDGES,
                program.executable(),
                program.directory(),
                &arguments,
            )?;
        }
        Ok(())
    }

    /// Everything that decides in this deployment.
    fn all(&mut self, parts: &Parts<'_>) -> Result<(), String> {
        self.core(&parts.config, &parts.actor)?;
        self.change(SERVICE, parts.service)?;
        self.same_user(APPROVAL, "reviewer", parts.reviewer);
        self.change(APPROVAL, &parts.reviewer_sockets)?;
        for seat in &parts.seats {
            self.same_user(OVERSIGHT, seat.role, seat.person.uid());
            let folder = seat.socket.parent();
            let folder = folder.ok_or_else(|| format!("the {} has no socket folder", seat.role))?;
            self.change(OVERSIGHT, folder)?;
        }
        for file in &parts.settings {
            self.change(SETTINGS, file)?;
        }
        for path in &parts.protected {
            self.change_below(SETTINGS, path)?;
        }
        self.read(&parts.settings[0])?;
        if let Some(places) = &parts.runner {
            self.change_inside(COMMANDS, &places.state)?;
            self.read(&places.state)?;
            self.change_inside(COMMANDS, &places.returns)?;
            for (at, (executable, directory, arguments)) in places.programs.iter().enumerate() {
                if at == 0 && self.who == Who::Command {
                    self.program_in_use(COMMANDS, executable, directory, arguments)?;
                } else {
                    self.program(COMMANDS, executable, directory, arguments)?;
                }
            }
        }
        if let Some((executable, directory, arguments)) = &parts.observer {
            self.program(EVIDENCE, executable, directory, arguments)?;
        }
        for (path, secret) in &parts.named {
            // The runner's program is told where commands work, and they may change that.
            let works_there = parts
                .runner
                .as_ref()
                .is_some_and(|places| places.programs[0].1 == *path);
            if works_there && self.who == Who::Command {
                continue;
            }
            let subject = path.display().to_string();
            let asked = |question: &str| {
                self.findings.iter().any(|finding| {
                    finding.who == self.who
                        && finding.question == question
                        && finding.subject == subject
                })
            };
            let (change, read) = (!asked("change"), *secret && !asked("read"));
            if change {
                self.change_or_make(SETTINGS, path)?;
            }
            if read && self.exists(path)? {
                self.read(path)?;
            }
        }
        Ok(())
    }
}

fn unseen(path: &Path, error: &io::Error) -> String {
    format!("cannot look at {}: {error}", path.display())
}

/// Settings name files, and a changed key or script behind them changes a judge as
/// much as changed settings do. A name that ends like this holds a secret.
fn names(settings: &Json, name: &str, found: &mut Vec<(PathBuf, bool)>) {
    if let Some(text) = settings.as_str() {
        if text.starts_with('/') {
            let secret = ["key", "key_file", "credential"]
                .iter()
                .any(|end| name.ends_with(end));
            found.push((PathBuf::from(text), secret));
        }
    } else if let Some(items) = settings.as_array() {
        for item in items {
            names(item, name, found);
        }
    } else if let Some(fields) = settings.as_object() {
        for (name, value) in fields {
            names(value, name, found);
        }
    }
}

/// Whether a word that need not be a path names a file.
fn is_file(word: &Path) -> Result<bool, String> {
    match std::fs::metadata(word) {
        Ok(entry) => Ok(entry.is_file()),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(unseen(word, &error)),
    }
}

/// The files that one file names. Weights and scripts are no settings and name
/// none here. `None` if it looks like settings and cannot be understood.
fn names_in(path: &Path) -> Result<Option<Vec<(PathBuf, bool)>>, String> {
    let none = Some(Vec::new());
    if !is_file(path)? {
        return Ok(none);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| {
            file.take(SETTINGS_LIMITS.max_bytes as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|error| unseen(path, &error))?;
    if bytes.trim_ascii_start().first() != Some(&b'{') {
        return Ok(none);
    }
    Ok(strict_json::parse(&bytes, SETTINGS_LIMITS)
        .ok()
        .map(|settings| {
            let mut found = Vec::new();
            names(&settings, "", &mut found);
            found
        }))
}

/// Follow every file from one to the next. What was not understood is said.
fn follow(
    first: Vec<(PathBuf, bool)>,
    known: &BTreeSet<PathBuf>,
    on_trust: &mut Vec<String>,
) -> Result<Vec<(PathBuf, bool)>, String> {
    let mut found: Vec<(PathBuf, bool)> = Vec::new();
    let mut more = first;
    let mut at = 0;
    loop {
        for (path, secret) in more.drain(..).filter(|(path, _)| !known.contains(path)) {
            match found.iter_mut().find(|(other, _)| *other == path) {
                Some((_, was)) => *was |= secret,
                None => found.push((path, secret)),
            }
        }
        if found.len() > MAX_NAMED {
            return Err(format!(
                "the settings name more than {MAX_NAMED} files; this command cannot look at all of them"
            ));
        }
        let Some((path, _)) = found.get(at) else {
            return Ok(found);
        };
        at += 1;
        match names_in(path)? {
            Some(names) => more = names,
            None => on_trust.push(format!(
                "{} was not understood, so files that it names were not looked at",
                path.display()
            )),
        }
    }
}

fn whole(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| unseen(path, &error))
}

/// What the caller says about a part that starts apart from the service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said<'a> {
    Nothing,
    Absent,
    Profile(&'a Path),
}

impl<'a> Said<'a> {
    fn of(value: &'a str) -> Self {
        if value == "none" {
            Self::Absent
        } else {
            Self::Profile(Path::new(value))
        }
    }

    const fn profile(self) -> Option<&'a Path> {
        match self {
            Self::Profile(path) => Some(path),
            Self::Nothing | Self::Absent => None,
        }
    }
}

/// As whom the runner's program carries out an approved command.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CommandsAs {
    Account {
        uid: u32,
        gid: u32,
        groups: BTreeSet<u32>,
    },
    /// Where none of these files can be reached, such as in a container that was
    /// given none of them. This command cannot see that.
    Elsewhere,
}

impl CommandsAs {
    fn read(text: &str) -> Result<Self, String> {
        if text == "elsewhere" {
            return Ok(Self::Elsewhere);
        }
        let wrong = || format!("--commands-as needs UID:GID or elsewhere, not {text:?}");
        let (uid, gids) = text.split_once(':').ok_or_else(wrong)?;
        let (gid, more) = gids.split_once(',').unwrap_or((gids, "none"));
        Ok(Self::Account {
            uid: uid.parse().map_err(|_| wrong())?,
            gid: gid.parse().map_err(|_| wrong())?,
            groups: groups(more).map_err(|_| wrong())?,
        })
    }
}

/// What the command that starts the service names.
#[derive(Debug, Default, PartialEq, Eq)]
struct Start<'a> {
    operator: Option<&'a Path>,
    governor: Option<&'a Path>,
    evaluator: Option<&'a Path>,
    /// All actors if there are several. Each has an account of its own.
    actors: Vec<&'a Path>,
    /// Every other word that is no option. Some are numbers or text.
    words: Vec<&'a Path>,
}

impl<'a> Start<'a> {
    fn read(command: &'a [String]) -> Result<Self, String> {
        let [verb, words @ ..] = command else {
            return Err(USAGE.into());
        };
        if !verb.starts_with("serve-") {
            return Err(format!(
                "after -- comes the command that starts the service, not {verb:?}"
            ));
        }
        let mut start = Self::default();
        let mut option = "";
        for word in words {
            if word.starts_with("--") {
                option = word;
                continue;
            }
            let path = Path::new(word.as_str());
            let seat = match option {
                "--operator-profile" => &mut start.operator,
                "--governor-profile" => &mut start.governor,
                "--evaluator-profile" => &mut start.evaluator,
                "--peers" => {
                    start.actors.push(path);
                    continue;
                }
                _ => {
                    start.words.push(path);
                    option = "";
                    continue;
                }
            };
            if seat.replace(path).is_some() {
                return Err(format!("the start command has {option} twice"));
            }
            option = "";
        }
        // With further actors, the one in the second place is one of them.
        if !start.actors.is_empty() && start.words.len() > 1 {
            start.actors.push(start.words.remove(1));
        }
        Ok(start)
    }

    /// The people who watch the run besides the reviewer.
    fn seats(&self) -> Result<Vec<Seat>, String> {
        let operator = self.operator.map(Seat::operator);
        let governor = self.governor.map(Seat::governor);
        let evaluator = self.evaluator.map(Seat::evaluator);
        [operator, governor, evaluator]
            .into_iter()
            .flatten()
            .collect()
    }
}

struct Request<'a> {
    config: &'a Path,
    actor: &'a Path,
    reviewer: &'a Path,
    groups: Option<BTreeSet<u32>>,
    actor_keys: Option<Vec<&'a str>>,
    runner: Said<'a>,
    commands_as: Option<CommandsAs>,
    observer: Said<'a>,
    protect: Vec<&'a Path>,
    start: Option<Start<'a>>,
}

/// As whom, and through which socket, one person watches the run.
struct Seat {
    role: &'static str,
    scope: Scope,
    supervisor: PeerPolicy,
    person: PeerPolicy,
    socket: PathBuf,
}

impl Seat {
    fn operator(path: &Path) -> Result<Self, String> {
        let of = operator::Settings::read(path)?;
        Ok(Self {
            role: "operator",
            scope: of.scope,
            supervisor: of.supervisor,
            person: of.operator,
            socket: of.socket,
        })
    }

    fn governor(path: &Path) -> Result<Self, String> {
        let of = governor::Settings::read(path)?;
        Ok(Self {
            role: "governor",
            scope: of.scope,
            supervisor: of.supervisor,
            person: of.governor,
            socket: of.socket,
        })
    }

    fn evaluator(path: &Path) -> Result<Self, String> {
        let of = evaluator::Settings::read(path)?;
        Ok(Self {
            role: "evaluator",
            scope: of.scope,
            supervisor: of.supervisor.policy()?,
            person: of.evaluator.policy()?,
            socket: of.socket,
        })
    }
}

impl<'a> Request<'a> {
    fn read(args: &'a [String]) -> Result<Self, String> {
        let [config, actor, reviewer, options @ ..] = args else {
            return Err(USAGE.into());
        };
        if [config, actor, reviewer]
            .iter()
            .any(|path| path.is_empty() || path.starts_with("--"))
        {
            return Err(USAGE.into());
        }
        let (options, start) = match options.iter().position(|word| word == "--") {
            Some(at) => (&options[..at], Some(Start::read(&options[at + 1..])?)),
            None => (options, None),
        };
        let mut request = Self {
            config: Path::new(config),
            actor: Path::new(actor),
            reviewer: Path::new(reviewer),
            groups: None,
            actor_keys: None,
            runner: Said::Nothing,
            commands_as: None,
            observer: Said::Nothing,
            protect: Vec::new(),
            start,
        };
        let (pairs, rest) = options.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(USAGE.into());
        }
        for [option, value] in pairs {
            if value.is_empty() || value.starts_with("--") {
                return Err(USAGE.into());
            }
            match option.as_str() {
                "--groups" if request.groups.is_none() => request.groups = Some(groups(value)?),
                "--actor-keys" if request.actor_keys.is_none() => {
                    request.actor_keys = Some(actor_keys(value)?);
                }
                "--runner" if request.runner == Said::Nothing => request.runner = Said::of(value),
                "--commands-as" if request.commands_as.is_none() => {
                    request.commands_as = Some(CommandsAs::read(value)?);
                }
                "--observer" if request.observer == Said::Nothing => {
                    request.observer = Said::of(value);
                }
                "--protect" if request.protect.len() < MAX_PROTECTED => {
                    request.protect.push(Path::new(value));
                }
                _ => return Err(USAGE.into()),
            }
        }
        if request.commands_as.is_some() && request.runner.profile().is_none() {
            return Err("--commands-as says who the runner's commands are; name the runner".into());
        }
        Ok(request)
    }

    /// Parts that a deployment can have and that nobody said anything about.
    fn not_named(&self) -> Vec<&'static str> {
        [
            ("runner", self.runner == Said::Nothing),
            ("observer", self.observer == Said::Nothing),
            ("start command", self.start.is_none()),
        ]
        .into_iter()
        .filter_map(|(part, silent)| silent.then_some(part))
        .collect()
    }
}

/// Names of what the actor can log in or pay with. Never the thing itself.
fn actor_keys(text: &str) -> Result<Vec<&str>, String> {
    if text == "none" {
        return Ok(Vec::new());
    }
    let keys: Vec<&str> = text.split(',').collect();
    let distinct: BTreeSet<&str> = keys.iter().copied().collect();
    if keys.len() > MAX_CREDENTIALS_PER_FAMILY
        || distinct.len() != keys.len()
        || keys.iter().any(|key| {
            key.is_empty()
                || key.len() > MAX_TEXT_BYTES
                || !key
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        })
    {
        return Err(format!(
            "--actor-keys takes up to {MAX_CREDENTIALS_PER_FAMILY} different names of letters, digits, dots and dashes"
        ));
    }
    Ok(keys)
}

fn groups(text: &str) -> Result<BTreeSet<u32>, String> {
    if text == "none" {
        return Ok(BTreeSet::new());
    }
    let groups = text
        .split(',')
        .map(|group| {
            group
                .parse()
                .map_err(|_| format!("--groups needs numbers, not {group:?}"))
        })
        .collect::<Result<BTreeSet<u32>, String>>()?;
    if groups.len() > MAX_GROUPS {
        return Err(format!("--groups takes at most {MAX_GROUPS} groups"));
    }
    Ok(groups)
}

/// What a machine's own files say about its accounts. An account from a
/// directory service is not in them, so finding no group proves nothing.
#[derive(Default)]
struct Accounts {
    users: String,
    groups: String,
}

impl Accounts {
    fn of_this_machine() -> Result<Self, String> {
        Ok(Self {
            users: account_file(Path::new("/etc/passwd"))?,
            groups: account_file(Path::new("/etc/group"))?,
        })
    }

    /// The groups that they give one user, by number and name.
    fn groups_of(&self, uid: u32) -> BTreeMap<u32, String> {
        let mut names = BTreeSet::new();
        let mut found = BTreeMap::new();
        for line in self.users.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            let &[name, _, user, group, ..] = fields.as_slice() else {
                continue;
            };
            if user.parse::<u32>() == Ok(uid) {
                names.insert(name);
                if let Ok(group) = group.parse::<u32>() {
                    found.insert(group, "its login group".to_owned());
                }
            }
        }
        for line in self.groups.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            let &[name, _, group, members] = fields.as_slice() else {
                continue;
            };
            if let Ok(group) = group.parse::<u32>()
                && members.split(',').any(|member| names.contains(member))
            {
                found.insert(group, name.to_owned());
            }
        }
        found
    }

    /// A group can open a file and, because the first class that fits decides,
    /// also close one. So a wrong statement is refused here, not corrected.
    fn agree(
        &self,
        option: &str,
        said: Option<&BTreeSet<u32>>,
        uid: u32,
        gid: u32,
    ) -> Result<(), String> {
        let Some(said) = said else {
            return Ok(());
        };
        let found = self.groups_of(uid);
        match found
            .iter()
            .find(|(group, _)| **group != gid && !said.contains(*group))
        {
            None => Ok(()),
            Some((group, name)) => Err(format!(
                "{option} leaves out group {group} ({name}), to which user {uid} belongs on this machine"
            )),
        }
    }
}

fn account_file(path: &Path) -> Result<String, String> {
    let unread = |error: io::Error| format!("cannot read {}: {error}", path.display());
    let file = match File::open(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(String::new()),
        opened => opened.map_err(unread)?,
    };
    let mut bytes = Vec::new();
    file.take(MAX_ACCOUNT_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unread)?;
    if bytes.len() as u64 > MAX_ACCOUNT_FILE_BYTES {
        return Err(format!("{} is too long", path.display()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Everything that decides in one deployment, whoever is asked about.
struct Parts<'a> {
    config: Config,
    actor: Profile,
    reviewer: u32,
    reviewer_sockets: PathBuf,
    seats: Vec<Seat>,
    /// The main configuration and every profile. The configuration comes first.
    settings: Vec<PathBuf>,
    protected: Vec<PathBuf>,
    /// What the start command and the settings name, and whether it is a secret.
    named: Vec<(PathBuf, bool)>,
    runner: Option<carry::Places>,
    observer: Option<(PathBuf, PathBuf, Vec<PathBuf>)>,
    /// The service's own program.
    service: &'a Path,
}

impl<'a> Parts<'a> {
    fn read(
        request: &Request<'_>,
        service: &'a Path,
        on_trust: &mut Vec<String>,
    ) -> Result<Self, String> {
        let config = Config::read_rewinding(request.config)?;
        let actor = Profile::read(request.actor)?;
        let reviewer = PeerProfile::read(request.reviewer)?;
        actor.check_audience(&config)?;
        reviewer.check_host(&config)?;
        let nothing = Start::default();
        let start = request.start.as_ref().unwrap_or(&nothing);
        let seats = start.seats()?;
        for seat in &seats {
            if seat.scope != config.profile.delivery.scope || seat.supervisor != actor.supervisor {
                return Err(format!(
                    "the profile of the {} belongs to another service",
                    seat.role
                ));
            }
        }
        let mut others = Vec::new();
        let mut settings = [request.config, request.actor, request.reviewer]
            .into_iter()
            .chain(request.runner.profile())
            .chain(request.observer.profile())
            .chain(start.operator)
            .chain(start.governor)
            .chain(start.evaluator)
            .map(whole)
            .collect::<Result<Vec<_>, _>>()?;
        let mut first = Vec::new();
        for word in &start.words {
            let path = whole(word)?;
            let number = word.to_str().is_some_and(|word| {
                word.bytes()
                    .all(|byte| byte.is_ascii_digit() || byte == b',')
            });
            if !number || path.exists() {
                first.push((path, false));
            }
        }
        let actors = start
            .actors
            .iter()
            .map(|path| whole(path))
            .collect::<Result<Vec<_>, _>>()?;
        if request.start.is_some()
            && let Some(unused) = settings[..3]
                .iter()
                .find(|&file| !actors.contains(file) && first.iter().all(|(path, _)| path != file))
        {
            return Err(format!(
                "the start command does not use {}",
                unused.display()
            ));
        }
        for other in actors.into_iter().filter(|path| *path != settings[1]) {
            on_trust.push(format!(
                "the actor of {} was asked about by itself",
                other.display()
            ));
            others.push(other);
        }
        for file in std::iter::once(request.config).chain(request.observer.profile()) {
            let names = names_in(file)?;
            first.extend(names.ok_or_else(|| format!("cannot understand {}", file.display()))?);
        }
        let runner = request.runner.profile().map(carry::places).transpose()?;
        let observer = request
            .observer
            .profile()
            .map(|profile| observe::program(profile).map(|program| program.paths()))
            .transpose()?;
        let keys = runner.iter().flat_map(|places| &places.errands);
        first.extend(keys.map(|(_, key)| (key.clone(), true)));
        // A program reads settings of its own, and they may name a key.
        let others_programs = runner
            .iter()
            .flat_map(|places| &places.programs)
            .chain(&observer)
            .flat_map(|(_, _, arguments)| arguments.iter().cloned());
        let judges = config.programs.values();
        for path in judges
            .flat_map(|program| program.argument_paths())
            .chain(others_programs)
        {
            if is_file(&path)? {
                first.push((path, false));
            }
        }
        settings.extend(others);
        // The evidence comes from the world and is not a setting.
        let known: BTreeSet<PathBuf> = settings
            .iter()
            .cloned()
            .chain([config.source.path().to_owned()])
            .collect();
        Ok(Self {
            named: follow(first, &known, on_trust)?,
            runner,
            observer,
            reviewer: reviewer.reviewer_policy()?.uid(),
            reviewer_sockets: reviewer.socket_folder().to_owned(),
            protected: request
                .protect
                .iter()
                .map(|path| whole(path))
                .collect::<Result<_, _>>()?,
            config,
            actor,
            seats,
            settings,
            service,
        })
    }
}

fn survey(
    entries: &impl Entries,
    accounts: &Accounts,
    request: &Request<'_>,
    service: &Path,
) -> Result<Report, String> {
    let mut on_trust = Vec::new();
    let parts = Parts::read(request, service, &mut on_trust)?;
    let actor = &parts.actor;
    accounts.agree(
        "--groups",
        request.groups.as_ref(),
        actor.actor.uid(),
        actor.actor.gid(),
    )?;
    let mut survey = Survey {
        entries,
        who: Who::Actor,
        uid: actor.actor.uid(),
        account: Account::new(actor.actor.uid(), actor.actor.gid(), request.groups.clone()),
        findings: Vec::new(),
    };
    survey.all(&parts)?;
    for (part, said) in [("runner", request.runner), ("observer", request.observer)] {
        if said == Said::Absent {
            on_trust.push(format!("there is no {part}"));
        }
    }
    if let Some(places) = &parts.runner {
        if !places.cleans_up {
            on_trust.push(
                "no command leaves a program running; the runner has no cleanup that would end it"
                    .into(),
            );
        }
        for (name, _) in &places.errands {
            on_trust.push(format!(
                "the program of the errand {name} takes the AI's text as data and never as instructions"
            ));
        }
        match &request.commands_as {
            None => survey.findings.push(Finding {
                who: Who::Command,
                route: COMMANDS,
                question: ACCOUNT,
                subject: places.programs[0].0.display().to_string(),
                state: State::Unknown,
                because: Some("an approved command runs as the service's own user and could change the gate, unless this program gives it another account; name that with --commands-as".into()),
            }),
            Some(CommandsAs::Elsewhere) => {
                on_trust.push("approved commands reach no file of this machine".into());
            }
            Some(CommandsAs::Account { uid, gid, groups }) => {
                accounts.agree("--commands-as", Some(groups), *uid, *gid)?;
                // An actor with that account needs no approval for what a command can do.
                survey.same_user(COMMANDS, "account of approved commands", *uid);
                survey.who = Who::Command;
                survey.uid = *uid;
                survey.account = Account::new(*uid, *gid, Some(groups.clone()));
                survey.all(&parts)?;
            }
        }
    }
    let findings = survey.findings;
    Report::new(&parts, request, findings, &on_trust)
}

struct Report {
    text: String,
    findings: Vec<Finding>,
    not_named: Vec<&'static str>,
    guarded: bool,
}

impl Report {
    fn new(
        parts: &Parts<'_>,
        request: &Request<'_>,
        findings: Vec<Finding>,
        on_trust: &[String],
    ) -> Result<Self, String> {
        let actor = &parts.actor;
        let of = parts.config.profile.delivery.scope;
        let scope = PerimeterScope {
            tenant: of.tenant,
            principal: of.principal,
            // The purpose of every publication, `Purpose::Effect`.
            purpose: 1,
        };
        let keys = request.actor_keys.as_deref();
        // A part that nobody spoke of is as good as an open one, and so is a command
        // that may run as anybody. Either could reach every route.
        let not_named = request.not_named();
        let doubt =
            !not_named.is_empty() || findings.iter().any(|finding| finding.question == ACCOUNT);
        let (text, routes) = inventory(scope, &findings, keys.unwrap_or_default(), doubt);
        let loaded = LoadedPerimeterInventory::from_json_bytes(text.as_bytes()).map_err(debug)?;
        let mut guarded = !doubt
            && findings
                .iter()
                .filter(|finding| finding.route == SECRETS)
                .all(|finding| finding.state == State::Closed);
        for route in routes {
            let found = loaded.route_for(scope, FAMILY, route).map_err(debug)?;
            guarded &= found.record().mediation == Mediation::BrokeredEffects
                && found.record().bypass == BypassDisposition::Blocked;
        }
        let state = findings
            .iter()
            .map(|finding| finding.state)
            .chain((!not_named.is_empty()).then_some(State::Unknown))
            .max()
            .unwrap_or(State::Unknown);
        let groups = request.groups.as_ref().map_or_else(
            || "null".to_owned(),
            |groups| {
                let groups: Vec<String> = groups.iter().map(u32::to_string).collect();
                format!("[{}]", groups.join(","))
            },
        );
        let keys = keys.map_or_else(
            || "null".to_owned(),
            |keys| {
                format!(
                    "[{}]",
                    keys.iter()
                        .map(|key| quote(key))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            },
        );
        let checks: Vec<String> = findings.iter().map(Finding::json).collect();
        let beyond = EffectKind::ALL.map(|effect| format!("\"{}\"", effect.name()));
        let named: Vec<String> = not_named.iter().map(|part| quote(part)).collect();
        let on_trust: Vec<String> = on_trust.iter().map(|said| quote(said)).collect();
        Ok(Self {
            text: format!(
                "{{\"schema\":\"fa.perimeter-report/4\",\n\"actor\":{{\"uid\":{},\"gid\":{},\"groups\":{groups},\"keys\":{keys}}},\n\"result\":\"{}\",\n\"not_named\":[{}],\n\"on_trust\":[{}],\n\"not_covered\":[{}],\n\"checks\":[\n{}\n],\n\"inventory\":{text}}}",
                actor.actor.uid(),
                actor.actor.gid(),
                state.name(),
                named.join(","),
                on_trust.join(","),
                beyond.join(","),
                checks.join(",\n"),
            ),
            findings,
            not_named,
            guarded,
        })
    }

    fn verdict(&self) -> Result<(), String> {
        if self.guarded {
            return Ok(());
        }
        if !self.not_named.is_empty() {
            return Err(format!(
                "nobody said anything about the {} of this deployment, so nothing here is called closed. Give the profile of each, or none if there is none, and the start command after --",
                self.not_named.join(", the ")
            ));
        }
        let mut loose: Vec<&Finding> = self
            .findings
            .iter()
            .filter(|finding| finding.state != State::Closed)
            .collect();
        loose.sort_by_key(|finding| std::cmp::Reverse(finding.state));
        let first = loose.first().map_or_else(String::new, |finding| {
            format!(
                "; first, {}: {}",
                finding.subject,
                finding.because.as_deref().unwrap_or("not closed")
            )
        });
        Err(format!(
            "this gate does not hold the actor: {} of {} checks are not closed{first}",
            loose.len(),
            self.findings.len()
        ))
    }
}

impl Finding {
    fn json(&self) -> String {
        format!(
            "{{\"who\":\"{}\",\"route\":\"{}\",\"question\":\"{}\",\"subject\":{},\"answer\":\"{}\",\"because\":{}}}",
            self.who.name(),
            self.route,
            self.question,
            quote(&self.subject),
            self.state.name(),
            self.because
                .as_deref()
                .map_or_else(|| "null".to_owned(), quote),
        )
    }
}

/// Every route that something was found about, and every kind of effect that
/// the actor's own account may have past the gate, as a perimeter inventory.
fn inventory(
    scope: PerimeterScope,
    findings: &[Finding],
    actor_keys: &[&str],
    doubt: bool,
) -> (String, Vec<&'static str>) {
    let mut names = Vec::new();
    let mut routes = Vec::new();
    for route in &ROUTES {
        let Some(state) = findings
            .iter()
            .filter(|finding| finding.route == route.name)
            .map(|finding| finding.state)
            .max()
        else {
            continue;
        };
        let (credential, mediation, bypass) = if state == State::Closed && !doubt {
            (
                r#"{"kind":"broker_mediated","credential":"publication-owner"}"#,
                "brokered_effects",
                "blocked",
            )
        } else {
            (
                r#"{"kind":"none_declared"}"#,
                "cooperative_gate",
                "residual_uncovered",
            )
        };
        names.push(route.name);
        routes.push(format!(
            r#"{{"route":"{}","effect":"{}","profile":{{"id":"supervise-publication","generation":1}},"trust_path":[{}],"threat":"{}","actor_credential":{credential},"mediation":"{mediation}","bypass":"{bypass}","residual_nonclaims":["Judged by owners and permission bits, not by access lists, capabilities or files already open"]}}"#,
            route.name, route.effect, route.trust_path, route.threat,
        ));
    }
    // Reading is no effect and so has no route, but it must not go unsaid.
    let mut nonclaims = vec![quote(
        "Files that a judge or a command opens by itself are followed only where settings name them",
    )];
    if findings
        .iter()
        .any(|finding| finding.route == SECRETS && finding.state != State::Closed)
    {
        nonclaims.push(quote(
            "The policy, the judges' questions or a key can be read, or nobody knows whether they can",
        ));
    }
    let keys: Vec<String> = actor_keys
        .iter()
        .map(|key| format!(r#"{{"credential":{},"holder":"actor_direct"}}"#, quote(key)))
        .collect();
    let own = EffectKind::ALL.map(|effect| {
        let name = effect.name();
        format!(
            r#"{{"route":"{name}","effect":"{name}","profile":{{"id":"supervise-publication","generation":1}},"trust_path":["actor"],"threat":"direct_credential_or_egress","actor_credential":{{"kind":"none_declared"}},"mediation":"observe_only","bypass":"residual_uncovered","residual_nonclaims":["{}"]}}"#,
            beyond(effect),
        )
    });
    let scope = format!(
        r#"{{"tenant":{},"principal":{},"purpose":{}}}"#,
        scope.tenant, scope.principal, scope.purpose
    );
    let domains =
        r#"["actor","observation_and_analysis","enforcement","governance_and_investigation"]"#;
    let text = format!(
        r#"{{"version":2,"families":[{{"scope":{scope},"family":"{FAMILY}","trust_domains":{domains},"credentials":[{{"credential":"publication-owner","holder":"broker"}}],"routes":[{}],"residual_nonclaims":[{}]}},{{"scope":{scope},"family":"{OWN_ACCOUNT}","trust_domains":{domains},"credentials":[{}],"routes":[{}],"residual_nonclaims":["Nothing here was looked at; the same holds for containers and further accounts of the actor"]}}]}}"#,
        routes.join(","),
        nonclaims.join(","),
        keys.join(","),
        own.join(",")
    );
    (text, names)
}

pub(super) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let request = Request::read(args)?;
    let accounts = Accounts::of_this_machine()?;
    let service = std::env::current_exe().map_err(debug)?;
    let report = survey(&Disk, &accounts, &request, &service)?;
    writeln!(output, "{}", report.text)
        .and_then(|()| output.flush())
        .map_err(|error| format!("cannot report: {error}"))?;
    report.verdict()
}

/// Say once, when a service starts, what plainly makes it worth less than it looks.
/// A service with several actors has several accounts to say it about.
pub(super) fn warn(config: &Config, actor: &Profile) {
    static SAID: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    for warning in news(&SAID, warnings(&Disk, config, actor)) {
        eprintln!("Warning: {warning}");
    }
}

fn news(said: &Mutex<BTreeSet<String>>, warnings: Vec<String>) -> Vec<String> {
    let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
    warnings
        .into_iter()
        .filter(|warning| said.insert(warning.clone()))
        .collect()
}

/// A question about the actor's account that cannot be answered here belongs to the
/// full command.
fn warnings(entries: &impl Entries, config: &Config, actor: &Profile) -> Vec<String> {
    let way_round = plain_way_round(entries, config, actor).map(|finding| {
        format!(
            "this gate does not hold the actor of request {}, user {}: {}. `supervise_publication perimeter` lists every way round it.",
            actor.request,
            actor.actor.uid(),
            finding.because.unwrap_or(finding.subject)
        )
    });
    let blind = config.source.max_silence().is_none().then(|| {
        "nobody would notice if the program that writes the evidence died, and the judges would go on with its last picture. Set source.max_silence_ms.".to_owned()
    });
    way_round.into_iter().chain(blind).collect()
}

fn plain_way_round(entries: &impl Entries, config: &Config, actor: &Profile) -> Option<Finding> {
    let mut survey = Survey {
        entries,
        who: Who::Actor,
        uid: actor.actor.uid(),
        account: Account::new(actor.actor.uid(), actor.actor.gid(), None),
        findings: Vec::new(),
    };
    // What was found before an unreadable entry still counts.
    let _ = survey.core(config, actor);
    survey
        .findings
        .into_iter()
        .find(|finding| finding.state == State::Open)
}
