//! Explicit independent evaluation on the original generated publication owner.
//! Creation and anchored recovery select the whole accounting contract before
//! source or token work. Recovery never restores old evaluator or human brands.
#[path = "evaluation/history.rs"]
mod history;
#[path = "evaluation/recovery.rs"]
pub(super) mod recovery;
use super::super::{andon_settings, evaluator};
use super::{
    Config, FileHumanReviewer, FileOversight, Inputs, PeerProfile, Profile, PublicationProfile,
    anchors, debug, exact_precheck, operator, recovery_requirements,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    credibility::FileIndependentEvaluator,
    stream::generated::checked::source::{
        GeneratedSourceProfile, evaluation::FileGeneratedEvaluationConfig,
    },
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

const USAGE: &str = "native evaluation requires serve-create, serve-open or their -checked forms with --native-text RECIPE, --andon ANDON_PROFILE, --evaluator-profile EVALUATOR_PROFILE and --retain-history-anchor NEW_OUTPUT; open additionally requires --history-anchor INPUT and --evaluation-recovery REQUIREMENTS and may select --after-message PREVIOUS_REQUEST or --finish-after-message PREVIOUS_REQUEST; optional precheck and paired operator/generation retain their original contracts; --evaluate-only selects an existing Message or Finish on open, may select --recovery-requirements NATIVE_REQUIREMENTS for historical policy selection, and excludes continuation, precheck, operator and live governor services";

pub(super) struct Options {
    accounting: PathBuf,
    peer: PathBuf,
    recovery: Option<PathBuf>,
    policy_requirements: Option<PathBuf>,
    evaluate_only: bool,
}

/// Own the entire opted-in grammar before other parsers can hide a conflicting
/// mode. Recovery and resident paths cannot silently discard evaluation.
pub(super) fn take_options(args: &[String]) -> Result<(Vec<String>, Option<Options>), String> {
    if !args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--andon"
                | "--evaluator-profile"
                | "--evaluation-recovery"
                | "--evaluate-only"
                | "--recovery-requirements"
        )
    }) {
        return Ok((args.to_vec(), None));
    }
    let (positional, open) = match args.first().map(String::as_str) {
        Some("serve-create") => (4, false),
        Some("serve-open") => (4, true),
        Some("serve-create-checked") => (5, false),
        Some("serve-open-checked") => (5, true),
        _ => return Err(USAGE.into()),
    };
    if args.len() < positional + 8
        || args[1..positional]
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut accounting = None;
    let mut peer = None;
    let mut recovery = None;
    let mut policy_requirements = None;
    let mut seen = BTreeSet::new();
    let mut continuing = false;
    let mut evaluate_only = false;
    let mut remaining = args[..positional].to_vec();
    let mut index = positional;
    while index < args.len() {
        if args[index] == "--evaluate-only" {
            if !open || std::mem::replace(&mut evaluate_only, true) {
                return Err(USAGE.into());
            }
            index += 1;
            continue;
        }
        let pair = args.get(index..index + 2).ok_or(USAGE)?;
        if pair[1].is_empty() || pair[1].starts_with("--") || !seen.insert(pair[0].as_str()) {
            return Err(USAGE.into());
        }
        match pair[0].as_str() {
            "--andon" => accounting = Some(PathBuf::from(&pair[1])),
            "--evaluator-profile" => peer = Some(PathBuf::from(&pair[1])),
            "--evaluation-recovery" if open => recovery = Some(PathBuf::from(&pair[1])),
            "--recovery-requirements" if open => {
                policy_requirements = Some(PathBuf::from(&pair[1]))
            }
            "--history-anchor" if open => remaining.extend_from_slice(pair),
            "--after-message" | "--finish-after-message" if open => {
                if std::mem::replace(&mut continuing, true) {
                    return Err(USAGE.into());
                }
                let previous = pair[1].parse::<u64>().map_err(|_| USAGE)?;
                if previous == 0 || previous.to_string() != pair[1] {
                    return Err(USAGE.into());
                }
                remaining.extend_from_slice(pair);
            }
            "--native-text"
            | "--retain-history-anchor"
            | "--precheck-profile"
            | "--operator-profile"
            | "--tower-generation" => remaining.extend_from_slice(pair),
            _ => return Err(USAGE.into()),
        }
        index += 2;
    }
    if !seen.contains("--native-text")
        || !seen.contains("--retain-history-anchor")
        || seen.contains("--operator-profile") != seen.contains("--tower-generation")
        || open != seen.contains("--history-anchor")
        || open != recovery.is_some()
        || (policy_requirements.is_some() && !evaluate_only)
        || (evaluate_only
            && [
                "--after-message",
                "--precheck-profile",
                "--operator-profile",
                "--tower-generation",
            ]
            .iter()
            .any(|flag| seen.contains(flag)))
    {
        return Err(USAGE.into());
    }
    Ok((
        remaining,
        Some(Options {
            accounting: accounting.ok_or(USAGE)?,
            peer: peer.ok_or(USAGE)?,
            recovery,
            policy_requirements,
            evaluate_only,
        }),
    ))
}

pub(super) struct Selection {
    settings: andon_settings::Settings,
    pub(super) peer: evaluator::Settings,
    inputs: Vec<PathBuf>,
    recovery: Option<recovery::Requirements>,
    policy_requirements: Option<recovery_requirements::Selection>,
    evaluate_only: bool,
}

impl Options {
    /// A live resident schedule owns the same accounting and recovery contracts.
    pub(super) fn live(accounting: PathBuf, peer: PathBuf, recovery: Option<PathBuf>) -> Self {
        Self {
            accounting,
            peer,
            recovery,
            policy_requirements: None,
            evaluate_only: false,
        }
    }

    pub(super) fn read(
        self,
        peers: (&Config, &Profile, &PeerProfile),
        services: (
            Option<&operator::Selection>,
            Option<&exact_precheck::Selection>,
            Option<&anchors::Selection>,
        ),
    ) -> Result<Selection, String> {
        self.load(peers.0, |peer, inputs| {
            check_contract_paths(peers, services, peer, inputs, &[])
        })
    }

    pub(super) fn load(
        self,
        config: &Config,
        admit: impl FnOnce(&evaluator::Settings, &[PathBuf]) -> Result<(), String>,
    ) -> Result<Selection, String> {
        let peer = evaluator::Settings::read(&self.peer)?;
        let mut inputs = vec![self.accounting.clone(), self.peer];
        inputs.extend(self.recovery.iter().cloned());
        inputs.extend(self.policy_requirements.iter().cloned());
        admit(&peer, &inputs)?;
        let settings = andon_settings::Settings::read(&self.accounting)?;
        if self.recovery.is_none() {
            settings.creation()?;
        }
        let recovery = self
            .recovery
            .as_deref()
            .map(recovery::Requirements::read)
            .transpose()?;
        let policy_requirements = self
            .policy_requirements
            .as_deref()
            .map(|path| recovery_requirements::Selection::read_historical(path, config))
            .transpose()?;
        Ok(Selection {
            settings,
            peer,
            inputs,
            recovery,
            policy_requirements,
            evaluate_only: self.evaluate_only,
        })
    }
}

/// Reserve all input names against the future service endpoints before reading
/// recovery requirements. Canonical parent resolution also covers absent sockets.
fn check_contract_paths(
    peers: (&Config, &Profile, &PeerProfile),
    services: (
        Option<&operator::Selection>,
        Option<&exact_precheck::Selection>,
        Option<&anchors::Selection>,
    ),
    evaluator: &evaluator::Settings,
    inputs: &[PathBuf],
    witnesses: &[PathBuf],
) -> Result<(), String> {
    let (config, actor, reviewer) = peers;
    let (operator, precheck, history) = services;
    let store = operator::resolve(&config.store)?;
    let source = operator::resolve(config.source.path())?;
    let mut endpoints = vec![
        actor.socket.clone(),
        reviewer.socket(actor.request),
        crate::workflow::control::socket_path(reviewer, actor.request),
        evaluator.socket_path().to_path_buf(),
    ];
    if let Some(operator) = operator {
        endpoints.push(operator.settings.socket.clone());
    }
    if let Some(precheck) = precheck {
        endpoints.push(precheck.settings.socket_path().to_path_buf());
    }
    let endpoints = endpoints
        .iter()
        .map(|path| operator::resolve(path))
        .collect::<Result<Vec<_>, _>>()?;
    let mut contracts = BTreeSet::new();
    for input in inputs {
        if !contracts.insert(operator::resolve(input)?) {
            return Err("native evaluation contracts require distinct paths".into());
        }
    }
    for input in inputs.iter().chain(witnesses) {
        let path = operator::resolve(input)?;
        if [&store, &source]
            .into_iter()
            .chain(&endpoints)
            .any(|reserved| overlaps(&path, reserved))
        {
            return Err("native evaluation inputs overlap the authority store, evidence source or service endpoints".into());
        }
    }
    for witness in witnesses {
        let path = operator::resolve(witness)?;
        if contracts.iter().any(|contract| overlaps(&path, contract)) {
            return Err("native publication witnesses overlap evaluation contracts".into());
        }
    }
    if let Some(history) = history {
        history.check_files(inputs)?;
        history.check_files(witnesses)?;
    }
    Ok(())
}

fn overlaps(left: &Path, right: &Path) -> bool {
    left.starts_with(right) || right.starts_with(left)
}

impl Selection {
    pub(super) fn evaluate_only(&self) -> bool {
        self.evaluate_only
    }

    /// A live grant can only promote the joint policy installed by this
    /// original evaluated bootstrap or independently selected recovery. It
    /// cannot upgrade marginal accounting or historical-only evaluation.
    pub(super) fn check_credibility_promotion(&self) -> Result<(), String> {
        if self.evaluate_only || self.settings.joint.is_none() {
            return Err("native helper-weight promotion requires the original joint evaluation/Andon profile and live evaluator".into());
        }
        Ok(())
    }

    /// All audiences, credentials, paths and declared modes are checked before
    /// a clock, exclusive listener, store creation or native numerical operation.
    pub(super) fn check(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        services: (
            Option<&operator::Selection>,
            Option<&exact_precheck::Selection>,
            Option<&anchors::Selection>,
        ),
        deployment: (bool, Option<&PublicationProfile>, Option<&Path>),
    ) -> Result<(), String> {
        let (open, publication, credibility) = deployment;
        if open != self.recovery.is_some()
            || credibility.is_some()
            || (self.policy_requirements.is_some() && (!open || !self.evaluate_only))
            || config.profile.delivery.clock_domain != crate::config::CLOCK_DOMAIN
        {
            return Err(USAGE.into());
        }
        if !open {
            self.settings.creation()?;
        }
        if let Some(publication) = publication {
            publication.check_native_evaluation()?;
        }
        let (operator, precheck, history) = services;
        if operator.is_some_and(|selected| selected.settings.credibility_promotion.is_some()) {
            self.check_credibility_promotion()?;
        }
        let history = history.ok_or(USAGE)?;
        if history.output().is_none() || history.input().is_some() != open {
            return Err(USAGE.into());
        }
        if operator.is_some_and(operator::Selection::is_governed)
            || (self.evaluate_only && (!open || operator.is_some() || precheck.is_some()))
        {
            return Err(USAGE.into());
        }
        check_contract_paths(
            (config, actor, reviewer),
            services,
            &self.peer,
            &self.inputs,
            publication.map_or(&[], PublicationProfile::input_paths),
        )?;
        self.peer.check_host(
            config,
            actor,
            reviewer,
            operator.map(|selected| &selected.settings),
            &[actor.request],
            self.settings.config.identity(),
        )?;
        let mut custody = vec![config.source.path()];
        custody.extend(self.inputs.iter().map(PathBuf::as_path));
        if let Some(precheck) = precheck {
            custody.push(precheck.settings.socket_path());
        }
        custody.push(history.output().expect("required above"));
        self.peer.check_custody_paths(&custody)?;
        let mut paths = self.inputs.clone();
        paths.push(self.peer.socket_path().to_path_buf());
        history.check_files(&paths)
    }

    /// The resident topology service already checks its evaluator against every
    /// actor and human key. Adding governance also checks the separately paid
    /// operator and governor; neither may hold the independent evaluator role.
    pub(super) fn check_governed_services(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        selected_operator: &operator::Selection,
        governor: &super::super::governor::Settings,
    ) -> Result<(), String> {
        if !selected_operator.is_governed()
            || (selected_operator.settings.credibility_promotion.is_some()
                && self.settings.joint.is_none())
        {
            return Err("native governed evaluation requires its original numerical operator and joint promotion contract".into());
        }
        self.peer.check_host(
            config,
            actor,
            reviewer,
            Some(&selected_operator.settings),
            &[actor.request],
            self.settings.config.identity(),
        )?;
        let evaluator = self.peer.evaluator.policy()?;
        let peer = governor.governor;
        if evaluator.uid() == peer.uid()
            && evaluator.gid() == peer.gid()
            && !matches!((evaluator.pid(), peer.pid()), (Some(a), Some(b)) if a != b)
        {
            return Err(
                "native evaluator and policy governor require disjoint credential sets".into(),
            );
        }
        let mut paths = self.inputs.iter().map(PathBuf::as_path).collect::<Vec<_>>();
        paths.push(self.peer.socket_path());
        selected_operator.check_topology_paths(&paths)?;
        governor.check_custody_paths(&paths)?;
        self.check_topology_paths(&[
            governor.socket.as_path(),
            selected_operator.settings.socket.as_path(),
        ])
    }

    pub(super) fn check_inputs(&self, paths: &[&Path]) -> Result<(), String> {
        self.peer.check_custody_paths(paths)?;
        let contracts = self
            .inputs
            .iter()
            .map(|path| operator::resolve(path))
            .collect::<Result<Vec<_>, _>>()?;
        for path in paths {
            if contracts.contains(&operator::resolve(path)?) {
                return Err(
                    "native evaluation contracts must not alias workflow or numerical inputs"
                        .into(),
                );
            }
        }
        Ok(())
    }

    pub(super) fn check_topology_paths(&self, paths: &[&Path]) -> Result<(), String> {
        let reserved = self
            .inputs
            .iter()
            .map(PathBuf::as_path)
            .chain(std::iter::once(self.peer.socket_path()))
            .map(operator::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        for path in paths {
            let path = operator::resolve(path)?;
            if reserved.iter().any(|other| overlaps(&path, other)) {
                return Err(
                    "native evaluation contracts or socket overlap topology custody".into(),
                );
            }
        }
        Ok(())
    }

    pub(super) fn create(
        &self,
        config: &Config,
        inputs: &Inputs,
        selected: GeneratedSourceProfile,
    ) -> Result<(FileOversight, FileHumanReviewer, FileIndependentEvaluator), String> {
        let evaluation = self.creation_config()?;
        let (host, roles) = FileOversight::create_generated_text_stream_from_source_evaluated(
            &config.store,
            config.profile.clone(),
            inputs.decoder.clone(),
            inputs.tokenizer.clone(),
            selected,
            evaluation,
        )
        .map_err(debug)?;
        Ok((host, roles.oversight.human, roles.evaluator))
    }

    pub(super) fn creation_config(&self) -> Result<FileGeneratedEvaluationConfig, String> {
        if self.recovery.is_some() || self.policy_requirements.is_some() || self.evaluate_only {
            return Err(USAGE.into());
        }
        self.settings.creation()?;
        let mut evaluation = FileGeneratedEvaluationConfig::new(self.settings.protocol.clone());
        if let Some(joint) = self.settings.joint {
            evaluation = evaluation.with_joint(joint).map_err(debug)?;
        }
        if let Some(watch) = self.settings.watch {
            evaluation = evaluation.with_reviewer_watch(watch).map_err(debug)?;
        }
        evaluation
            .with_andon(self.settings.config.clone())
            .map_err(debug)
    }
}
