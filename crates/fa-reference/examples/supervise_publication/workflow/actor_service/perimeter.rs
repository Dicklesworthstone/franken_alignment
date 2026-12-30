//! `perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE ...`: could the actor get
//! round the gate?
//!
//! The gate controls an actor only while the actor's own account cannot change
//! the record, the evidence, the judges, the settings or the programs, and is
//! not the account of the service or of a person who watches it. This command
//! looks at exactly those files of one deployment and changes nothing. What it
//! finds fills the perimeter inventory, and the inventory's own lookup decides:
//! it calls a route brokered only if no way round it was found. A part whose
//! profile it was not given is named in the report, never passed over.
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
use fa_reference::perimeter::{BypassDisposition, Mediation, PerimeterScope};
use fa_reference::perimeter_inventory::{EffectKind, LoadedPerimeterInventory};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Once;

#[cfg(test)]
#[path = "perimeter/tests.rs"]
mod tests;

const USAGE: &str = "usage: supervise_publication perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE [--groups none|GID[,GID...]] [--runner RUNNER_PROFILE] [--observer OBSERVER_PROFILE] [--operator OPERATOR_PROFILE] [--governor GOVERNOR_PROFILE] [--evaluator EVALUATOR_PROFILE] [--protect PATH]...";
const FAMILY: &str = "publication-gate";
/// What the actor does with its own account, without asking the gate.
const OWN_ACCOUNT: &str = "own-account";
const MAX_GROUPS: usize = 256;
const MAX_ACCOUNT_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PROTECTED: usize = 64;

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

#[derive(Clone, Debug, PartialEq, Eq)]
struct Finding {
    route: &'static str,
    question: &'static str,
    subject: String,
    state: State,
    because: Option<String>,
}

fn explain(way: &Way) -> String {
    let path = way.path.display();
    match way.by {
        By::Administrator => "the actor is the system's administrator".into(),
        By::Owner => format!("the actor owns {path}"),
        By::Write => format!("the actor may write {path}"),
        By::Replace => format!("the actor may replace what is in {path}"),
        By::Read => format!("the actor may read {path}"),
    }
}

/// Asks about one deployment on behalf of one account.
struct Survey<'a, E> {
    entries: &'a E,
    account: Account,
    findings: Vec<Finding>,
}

impl<E: Entries> Survey<'_, E> {
    fn note(&mut self, route: &'static str, question: &'static str, path: &Path, answer: &Answer) {
        let (state, because) = match answer {
            Answer::Closed => (State::Closed, None),
            Answer::Open(way) => (State::Open, Some(explain(way))),
            Answer::Unknown { group, way } => (
                State::Unknown,
                Some(format!(
                    "{}, depending on its membership in group {group}; name its groups with --groups",
                    explain(way)
                )),
            ),
        };
        self.findings.push(Finding {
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
        self.change(route, executable)?;
        self.change(route, directory)?;
        for argument in arguments {
            self.change_or_make(route, argument)?;
        }
        Ok(())
    }

    fn same_user(&mut self, route: &'static str, role: &str, uid: u32, actor: u32) {
        let same = uid == actor;
        self.findings.push(Finding {
            route,
            question: "same_user",
            subject: format!("user {uid}, the {role}"),
            state: if same { State::Open } else { State::Closed },
            because: same.then(|| {
                format!("the actor runs as the same user as the {role} and may act as it")
            }),
        });
    }

    /// What the service itself knows when it starts.
    fn core(&mut self, config: &Config, actor: &Profile) -> Result<(), String> {
        self.same_user(
            SERVICE,
            "service",
            actor.supervisor.uid(),
            actor.actor.uid(),
        );
        if self.exists(&config.store)? {
            self.change_inside(PUBLICATION, &config.store)?;
            self.read(&config.store)?;
        } else {
            self.change_or_make(PUBLICATION, &config.store)?;
        }
        self.change_or_make(EVIDENCE, config.source.path())?;
        for program in config.programs.values() {
            let arguments: Vec<PathBuf> = program.argument_paths().map(Path::to_owned).collect();
            self.program(
                JUDGES,
                program.executable(),
                program.directory(),
                &arguments,
            )?;
        }
        Ok(())
    }
}

fn unseen(path: &Path, error: &io::Error) -> String {
    format!("cannot look at {}: {error}", path.display())
}

struct Request<'a> {
    config: &'a Path,
    actor: &'a Path,
    reviewer: &'a Path,
    groups: Option<BTreeSet<u32>>,
    runner: Option<&'a Path>,
    observer: Option<&'a Path>,
    operator: Option<&'a Path>,
    governor: Option<&'a Path>,
    evaluator: Option<&'a Path>,
    protect: Vec<&'a Path>,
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
        let mut request = Self {
            config: Path::new(config),
            actor: Path::new(actor),
            reviewer: Path::new(reviewer),
            groups: None,
            runner: None,
            observer: None,
            operator: None,
            governor: None,
            evaluator: None,
            protect: Vec::new(),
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
                "--runner" if request.runner.is_none() => request.runner = Some(Path::new(value)),
                "--observer" if request.observer.is_none() => {
                    request.observer = Some(Path::new(value));
                }
                "--operator" if request.operator.is_none() => {
                    request.operator = Some(Path::new(value));
                }
                "--governor" if request.governor.is_none() => {
                    request.governor = Some(Path::new(value));
                }
                "--evaluator" if request.evaluator.is_none() => {
                    request.evaluator = Some(Path::new(value));
                }
                "--protect" if request.protect.len() < MAX_PROTECTED => {
                    request.protect.push(Path::new(value));
                }
                _ => return Err(USAGE.into()),
            }
        }
        Ok(request)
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

    /// Parts that a deployment can have and that nobody told this command about.
    /// It cannot know whether they exist.
    fn not_named(&self) -> Vec<&'static str> {
        [
            ("runner", self.runner),
            ("observer", self.observer),
            ("operator", self.operator),
            ("governor", self.governor),
            ("evaluator", self.evaluator),
        ]
        .into_iter()
        .filter_map(|(part, profile)| profile.is_none().then_some(part))
        .collect()
    }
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
    fn agree(&self, said: Option<&BTreeSet<u32>>, uid: u32, gid: u32) -> Result<(), String> {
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
                "--groups leaves out group {group} ({name}), to which user {uid} belongs on this machine"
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

fn survey(
    entries: &impl Entries,
    accounts: &Accounts,
    request: &Request<'_>,
    service: &Path,
) -> Result<Report, String> {
    let config = Config::read_rewinding(request.config)?;
    let actor = Profile::read(request.actor)?;
    let reviewer = PeerProfile::read(request.reviewer)?;
    actor.check_audience(&config)?;
    reviewer.check_host(&config)?;
    accounts.agree(
        request.groups.as_ref(),
        actor.actor.uid(),
        actor.actor.gid(),
    )?;
    let mut survey = Survey {
        entries,
        account: Account::new(actor.actor.uid(), actor.actor.gid(), request.groups.clone()),
        findings: Vec::new(),
    };
    survey.core(&config, &actor)?;
    survey.change(SERVICE, service)?;
    survey.same_user(
        APPROVAL,
        "reviewer",
        reviewer.reviewer_policy()?.uid(),
        actor.actor.uid(),
    );
    survey.change(APPROVAL, reviewer.socket_folder())?;
    for seat in request.seats()? {
        let role = seat.role;
        if seat.scope != config.profile.delivery.scope || seat.supervisor != actor.supervisor {
            return Err(format!(
                "the profile of the {role} belongs to another service"
            ));
        }
        survey.same_user(OVERSIGHT, role, seat.person.uid(), actor.actor.uid());
        let folder = seat.socket.parent();
        let folder = folder.ok_or_else(|| format!("the {role} has no socket folder"))?;
        survey.change(OVERSIGHT, folder)?;
    }
    let whole = |path: &Path| std::path::absolute(path).map_err(|error| unseen(path, &error));
    for file in [request.config, request.actor, request.reviewer]
        .into_iter()
        .chain(request.runner)
        .chain(request.observer)
        .chain(request.operator)
        .chain(request.governor)
        .chain(request.evaluator)
        .chain(request.protect.iter().copied())
    {
        survey.change(SETTINGS, &whole(file)?)?;
    }
    survey.read(&whole(request.config)?)?;
    if let Some(runner) = request.runner {
        let places = carry::places(runner)?;
        survey.change_inside(COMMANDS, &places.state)?;
        survey.read(&places.state)?;
        survey.change_inside(COMMANDS, &places.returns)?;
        for (executable, directory, arguments) in &places.programs {
            survey.program(COMMANDS, executable, directory, arguments)?;
        }
    }
    if let Some(observer) = request.observer {
        let (executable, directory, arguments) = observe::program(observer)?.paths();
        survey.program(EVIDENCE, &executable, &directory, &arguments)?;
    }
    Report::new(&config, &actor, request, survey.findings)
}

struct Report {
    text: String,
    findings: Vec<Finding>,
    guarded: bool,
}

impl Report {
    fn new(
        config: &Config,
        actor: &Profile,
        request: &Request<'_>,
        findings: Vec<Finding>,
    ) -> Result<Self, String> {
        let of = config.profile.delivery.scope;
        let scope = PerimeterScope {
            tenant: of.tenant,
            principal: of.principal,
            // The purpose of every publication, `Purpose::Effect`.
            purpose: 1,
        };
        let (text, routes) = inventory(scope, &findings);
        let loaded = LoadedPerimeterInventory::from_json_bytes(text.as_bytes()).map_err(debug)?;
        let mut guarded = findings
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
            .max()
            .unwrap_or(State::Unknown);
        let groups = request.groups.as_ref().map_or_else(
            || "null".to_owned(),
            |groups| {
                let groups: Vec<String> = groups.iter().map(u32::to_string).collect();
                format!("[{}]", groups.join(","))
            },
        );
        let checks: Vec<String> = findings.iter().map(Finding::json).collect();
        let beyond = EffectKind::ALL.map(|effect| format!("\"{}\"", effect.name()));
        let not_named: Vec<String> = request
            .not_named()
            .into_iter()
            .map(|part| format!("\"{part}\""))
            .collect();
        Ok(Self {
            text: format!(
                "{{\"schema\":\"fa.perimeter-report/3\",\n\"actor\":{{\"uid\":{},\"gid\":{},\"groups\":{groups}}},\n\"result\":\"{}\",\n\"not_named\":[{}],\n\"not_covered\":[{}],\n\"checks\":[\n{}\n],\n\"inventory\":{text}}}",
                actor.actor.uid(),
                actor.actor.gid(),
                state.name(),
                not_named.join(","),
                beyond.join(","),
                checks.join(",\n"),
            ),
            findings,
            guarded,
        })
    }

    fn verdict(&self) -> Result<(), String> {
        if self.guarded {
            return Ok(());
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
            "{{\"route\":\"{}\",\"question\":\"{}\",\"subject\":{},\"answer\":\"{}\",\"because\":{}}}",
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
fn inventory(scope: PerimeterScope, findings: &[Finding]) -> (String, Vec<&'static str>) {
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
        let (credential, mediation, bypass) = if state == State::Closed {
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
        r#"{{"version":2,"families":[{{"scope":{scope},"family":"{FAMILY}","trust_domains":{domains},"credentials":[{{"credential":"publication-owner","holder":"broker"}}],"routes":[{}],"residual_nonclaims":["Files that a judge or a command opens by itself are not followed"]}},{{"scope":{scope},"family":"{OWN_ACCOUNT}","trust_domains":{domains},"credentials":[],"routes":[{}],"residual_nonclaims":["Nothing here was looked at; the same holds for containers and further accounts of the actor"]}}]}}"#,
        routes.join(","),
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
pub(super) fn warn(config: &Config, actor: &Profile) {
    static SAID: Once = Once::new();
    SAID.call_once(|| {
        for warning in warnings(&Disk, config, actor) {
            eprintln!("Warning: {warning}");
        }
    });
}

/// A question about the actor's account that cannot be answered here belongs to the
/// full command.
fn warnings(entries: &impl Entries, config: &Config, actor: &Profile) -> Vec<String> {
    let way_round = plain_way_round(entries, config, actor).map(|finding| {
        format!(
            "this gate does not hold the actor: {}. `supervise_publication perimeter` lists every way round it.",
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
