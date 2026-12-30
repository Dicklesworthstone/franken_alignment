//! The original native text lifecycle with independently retained topology.
//! Generation, human review and final publication keep their original owners.
use super::{
    Config, Control, Deadline, ElapsedTick, FileHumanReviewer, FileOversight, FileSupervisedDriver,
    Inputs, PeerProfile, Profile, PublicationProfile, anchors, debug, evaluation, exact_precheck,
    operator,
};
use crate::workflow::continuation::{
    checkpoint::{AcknowledgedOutput, Output},
    creation::topology::Selection as Creation,
    guarded::mediated::profile::{History, Selection as Continuation},
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    credibility::FileIndependentEvaluator,
    driver::topology::{FileDriverTopology, checkpoint::TopologyCheckpoint},
    governance::campaigns::FilePolicyGovernor,
    guarded::{FileCampaignRequirement, FileRecoveryRequirements, anchored::FileHistoryAnchor},
    mediation::FileMediationObserver,
    stream::generated::checked::source::GeneratedSourceProfile,
};
use fa_reference::action::consequence::mediation::CutCheck;
use std::{
    collections::BTreeSet,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[path = "topology/recovery.rs"]
mod recovery;
pub(super) use recovery::begin_original_with_inventory;

const USAGE: &str = "native topology requires serve-create/open (optionally -checked), --native-text RECIPE, --topology-profile PROFILE and --retain-history-anchor NEW_OUTPUT; open additionally requires --history-anchor INPUT and optionally --after-message or --finish-after-message; optional --precheck-profile and paired --operator-profile/--tower-generation retain original exact disclosure, observation, paid receipt reconciliation, undispatched cancellation, Unknown abandonment, paid target narrowing, admission-Stop and paid held-review convening grants; original Andon-window grants additionally require independent accounting/evaluator profiles; complete native publication profiles are retained, while independent evaluation retains bounded producer catch-up and excludes held-out joint qualification";

/// Own the complete composition before another parser can consume an option.
/// Optional native supervision admits read/Fence, paid receipt reconciliation,
/// undispatched cancellation, Unknown abandonment, paid target narrowing and
/// held-review grants, independently accounted Andon-window registration and
/// selected actor prechecks.
/// Governor, sequence and other topology mutations still require their separate
/// composition and refuse before owner startup.
pub(super) fn take_option(args: &[String]) -> Result<(Vec<String>, Option<PathBuf>), String> {
    if !args.iter().any(|arg| arg == "--topology-profile") {
        return Ok((args.to_vec(), None));
    }
    let (open, positional) = match args.first().map(String::as_str) {
        Some("serve-create") => (false, 4),
        Some("serve-open") => (true, 4),
        Some("serve-create-checked") => (false, 5),
        Some("serve-open-checked") => (true, 5),
        _ => return Err(USAGE.into()),
    };
    if args.len() < positional
        || args[1..positional]
            .iter()
            .any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut seen = BTreeSet::new();
    let mut remaining = args[..positional].to_vec();
    let mut selected = None;
    let mut continuation = false;
    let mut index = positional;
    while index < args.len() {
        if args[index] == "--evaluate-only" {
            if !open || !seen.insert("--evaluate-only") {
                return Err(USAGE.into());
            }
            remaining.push(args[index].clone());
            index += 1;
            continue;
        }
        let pair = args.get(index..index + 2).ok_or(USAGE)?;
        index += 2;
        if pair[1].is_empty() || pair[1].starts_with("--") || !seen.insert(pair[0].as_str()) {
            return Err(USAGE.into());
        }
        match pair[0].as_str() {
            "--topology-profile" => selected = Some(PathBuf::from(&pair[1])),
            "--native-text"
            | "--retain-history-anchor"
            | "--precheck-profile"
            | "--operator-profile"
            | "--tower-generation" => remaining.extend_from_slice(pair),
            "--andon" | "--evaluator-profile" => remaining.extend_from_slice(pair),
            "--evaluation-recovery" | "--recovery-requirements" if open => {
                remaining.extend_from_slice(pair)
            }
            "--history-anchor" if open => remaining.extend_from_slice(pair),
            "--after-message" | "--finish-after-message" if open && !continuation => {
                continuation = true;
                remaining.extend_from_slice(pair);
            }
            _ => return Err(USAGE.into()),
        }
    }
    if (seen.contains("--recovery-requirements") && !seen.contains("--evaluate-only"))
        || (seen.contains("--evaluate-only")
            && (!seen.contains("--andon")
                || [
                    "--after-message",
                    "--precheck-profile",
                    "--operator-profile",
                    "--tower-generation",
                ]
                .iter()
                .any(|flag| seen.contains(flag))))
        || seen.contains("--andon") != seen.contains("--evaluator-profile")
        || seen.contains("--operator-profile") != seen.contains("--tower-generation")
        || seen.contains("--evaluation-recovery") != (open && seen.contains("--andon"))
        || !seen.contains("--native-text")
        || !seen.contains("--retain-history-anchor")
        || (open && !seen.contains("--history-anchor"))
    {
        return Err(USAGE.into());
    }
    Ok((remaining, selected))
}

enum Kind {
    Create(Creation),
    Recover {
        selection: Continuation,
        history: History,
    },
}

pub(super) struct Selection {
    kind: Kind,
    profile: PathBuf,
    output: PathBuf,
    evaluation_compatible: bool,
}

impl Selection {
    pub(super) fn read(
        config: &Config,
        path: &Path,
        open: bool,
        history: Option<&anchors::Selection>,
        publication: Option<&PublicationProfile>,
    ) -> Result<Self, String> {
        // The original native bootstrap retains the COMPLETE feed and held-out
        // joint selection. Independent live evaluation retains feeds and exact
        // snapshot fallback and bounded producer catch-up; only a held-out
        // qualification capsule remains excluded. Remember that admission
        // before any evaluator files can be selected.
        let evaluation_compatible =
            publication.is_none_or(|selected| selected.check_native_evaluation().is_ok());
        let history = history.ok_or(USAGE)?;
        if history.output().is_none() || open != history.input().is_some() {
            return Err(USAGE.into());
        }
        let kind = if open {
            let selection = Continuation::read(path)?;
            if !selection.checkpoint_selected() || !selection.retention_requested() {
                return Err("native topology recovery requires fa.mediated-submit/2 with a new retain_checkpoint".into());
            }
            let topology_history = selection.history(config, &mut || Ok(()))?;
            let saved = topology_history.checkpoint().ok_or(USAGE)?;
            topology_history.minimum(history.input().ok_or(USAGE)?, saved.minimum())?;
            Kind::Recover {
                selection,
                history: topology_history,
            }
        } else {
            let selection = Creation::read(path)?;
            if selection.acknowledged_output().is_none() {
                return Err("native topology creation requires fa.mediated-create/2 with a new retain_checkpoint".into());
            }
            Kind::Create(selection)
        };
        let output = match &kind {
            Kind::Create(selection) => selection.acknowledged_output(),
            Kind::Recover { selection, .. } => selection.acknowledged_output(),
        }
        .ok_or(USAGE)?;
        let output = AcknowledgedOutput::admit(config, output)?
            .path()
            .to_path_buf();
        let selected = Self {
            kind,
            profile: path.to_path_buf(),
            output,
            evaluation_compatible,
        };
        if let Some(publication) = publication {
            let paths: Vec<_> = publication
                .input_paths()
                .iter()
                .map(PathBuf::as_path)
                .collect();
            selected.check_files(&paths)?;
            history.check_files(publication.input_paths())?;
        }
        Ok(selected)
    }

    pub(super) fn input_paths(&self) -> Vec<&Path> {
        let mut paths: Vec<_> = match &self.kind {
            Kind::Create(selection) => selection.input_paths().into(),
            Kind::Recover { selection, .. } => selection.input_paths(),
        };
        paths.push(self.profile.as_path());
        paths
    }

    /// Include the independently retained output when reserving new services.
    pub(super) fn custody_paths(&self) -> Vec<&Path> {
        let mut paths = self.input_paths();
        paths.push(&self.output);
        paths
    }

    pub(super) fn check_evaluation(
        &self,
        evaluation: &evaluation::Selection,
    ) -> Result<(), String> {
        if !self.evaluation_compatible {
            return Err(
                "native topology evaluation cannot compose held-out joint qualification".into(),
            );
        }
        let mut paths = self.input_paths();
        paths.push(&self.output);
        evaluation.check_topology_paths(&paths)
    }

    /// Observation, paid receipt controls, paid target narrowing, admission Stop,
    /// held-review convening, Andon-window registration and joint-qualified
    /// helper-weight promotion operate on this same owner. Evaluation and its
    /// original joint policy remain independently selected before numerical
    /// reads or owner creation.
    pub(super) fn check_services(
        &self,
        selected_operator: Option<&operator::Selection>,
        precheck: Option<&exact_precheck::Selection>,
        evaluation: Option<&evaluation::Selection>,
    ) -> Result<(), String> {
        self.check_services_selected(selected_operator, precheck, evaluation, false)
    }

    /// Resident control must carry the constructor's explicit source-control
    /// selection. The resident scheduler independently validates its quiet
    /// first Message; a single-request service never opens that opportunity.
    pub(super) fn check_resident_services(
        &self,
        selected_operator: Option<&operator::Selection>,
        precheck: Option<&exact_precheck::Selection>,
        evaluation: Option<&evaluation::Selection>,
    ) -> Result<(), String> {
        self.check_services_selected(selected_operator, precheck, evaluation, true)
    }

    fn check_services_selected(
        &self,
        selected_operator: Option<&operator::Selection>,
        precheck: Option<&exact_precheck::Selection>,
        evaluation: Option<&evaluation::Selection>,
        resident: bool,
    ) -> Result<(), String> {
        if let Some(selected) = selected_operator {
            let settings = &selected.settings;
            // Reconcile, Cancel and Abandon use this original owner's existing
            // transitions. Each grant pays its own numerical replay allowance
            // at native admission. Cancellation requires proven non-dispatch;
            // abandonment preserves charged Unknown liability. None acquires
            // fresh source or publication authority, and final paired retention
            // captures its acknowledgment at the same source-work cut.
            // Narrowing keeps its independently funded original target-ceiling
            // transition. A retained request resumes only through the driver's
            // checked narrowing chain and a fresh original human exchange;
            // topology certification and the final source check still apply.
            if selected.is_governed()
                || settings.policy_promotion.is_some()
                || settings.stream_reset.is_some()
                || (settings.topology_control.is_some()
                    && !(resident && selected.is_topology_control()))
            {
                return Err("native topology supervision requires original observation, paid receipt reconciliation, undispatched cancellation, Unknown abandonment, paid target narrowing, admission-Stop, paid held-review, accounted Andon-window or joint-qualified helper-weight grants; source control requires its explicitly selected resident Message workflow".into());
            }
            if settings.andon_window.is_some() && evaluation.is_none() {
                return Err("native topology Andon-window registration requires independently selected accounting and evaluator profiles".into());
            }
            if settings.credibility_promotion.is_some() {
                let evaluation = evaluation.ok_or(
                    "native topology helper-weight promotion requires independently selected joint accounting and evaluator profiles",
                )?;
                evaluation.check_credibility_promotion()?;
            }
        }
        let endpoints = selected_operator
            .map(|selected| selected.settings.socket.as_path())
            .into_iter()
            .chain(precheck.map(|selected| selected.settings.socket_path()));
        // Protect live graph/inventory, frozen recovery inputs and the NEW
        // output against each endpoint, including symlinked ancestors and
        // hard-linked existing inputs. This also checks in-memory callers.
        for endpoint in endpoints {
            let endpoint = operator::resolve(endpoint)?;
            let endpoint_metadata = match std::fs::metadata(&endpoint) {
                Ok(metadata) => Some(metadata),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(debug(error)),
            };
            for input in self.custody_paths() {
                let input = operator::resolve(input)?;
                let aliases_inode = match (&endpoint_metadata, std::fs::metadata(&input)) {
                    (Some(endpoint), Ok(input)) => {
                        (endpoint.dev(), endpoint.ino()) == (input.dev(), input.ino())
                    }
                    (_, Err(error)) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(debug(error));
                    }
                    _ => false,
                };
                if endpoint.starts_with(&input) || input.starts_with(&endpoint) || aliases_inode {
                    return Err("native supervision endpoint aliases original topology source or checkpoint custody".into());
                }
            }
        }
        Ok(())
    }

    pub(super) fn check_mode(&self, open: bool) -> Result<(), String> {
        if open != matches!(&self.kind, Kind::Recover { .. }) {
            return Err("native topology bootstrap and service mode disagree".into());
        }
        Ok(())
    }

    pub(super) fn check(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        history: Option<&anchors::Selection>,
    ) -> Result<(), String> {
        let history = history.ok_or(USAGE)?;
        if history.output().is_none() {
            return Err(USAGE.into());
        }
        let mut custody: Vec<_> = self
            .input_paths()
            .into_iter()
            .map(Path::to_path_buf)
            .collect();
        custody.push(self.output.clone());
        history.check_files(&custody)?;
        let mut forbidden = self.input_paths();
        let endpoints = [
            actor.socket.clone(),
            reviewer.socket(actor.request),
            crate::workflow::control::socket_path(reviewer, actor.request),
        ];
        forbidden.extend(endpoints.iter().map(PathBuf::as_path));
        forbidden.push(config.source.path());
        self.check_files(&forbidden)?;
        AcknowledgedOutput::admit(config, &self.output)?;
        Ok(())
    }

    pub(super) fn check_files(&self, paths: &[&Path]) -> Result<(), String> {
        for path in paths {
            let input = operator::resolve(path)?;
            if input.starts_with(&self.output) || self.output.starts_with(&input) {
                return Err(
                    "native topology checkpoint output aliases a selected input or endpoint".into(),
                );
            }
        }
        Ok(())
    }
}

/// One admitted output pair remains responsible for the same acknowledged cut
/// from the first durable image through replay, source binding and publication.
pub(super) struct Custody<'a> {
    selection: &'a Selection,
    history: &'a anchors::Selection,
    archive: AcknowledgedOutput,
    output: Option<Output>,
    source: Option<FileDriverTopology>,
    observer: Option<FileMediationObserver>,
    fence: Option<TopologyCheckpoint>,
}

pub(super) struct Captured {
    history: Result<FileHistoryAnchor, String>,
    topology: Result<TopologyCheckpoint, String>,
}

impl Captured {
    pub(super) fn check(&self) -> Result<(), String> {
        self.history.as_ref().map_err(Clone::clone)?;
        self.topology.as_ref().map_err(Clone::clone)?;
        Ok(())
    }

    fn pair(
        mut history: Result<FileHistoryAnchor, String>,
        mut topology: Result<TopologyCheckpoint, String>,
    ) -> Self {
        if let (Ok(anchor), Ok(source)) = (&history, &topology)
            && anchor != source.history_anchor()
        {
            let error = "native history and topology custody describe different acknowledged cuts"
                .to_owned();
            history = Err(error.clone());
            topology = Err(error);
        }
        Captured { history, topology }
    }
}

impl<'a> Custody<'a> {
    pub(super) fn admit(
        config: &Config,
        selection: &'a Selection,
        history: Option<&'a anchors::Selection>,
    ) -> Result<Self, String> {
        Ok(Self {
            selection,
            history: history.ok_or(USAGE)?,
            archive: AcknowledgedOutput::admit(config, &selection.output)?,
            output: None,
            source: None,
            observer: None,
            fence: None,
        })
    }

    pub(super) fn input_history(&self) -> Option<&FileHistoryAnchor> {
        self.history.input()
    }

    pub(super) fn start<F>(
        &mut self,
        config: &Config,
        inputs: &Inputs,
        selected: GeneratedSourceProfile,
        evaluation: Option<&evaluation::Selection>,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<
        (
            FileOversight,
            FileHumanReviewer,
            Option<FileIndependentEvaluator>,
        ),
        String,
    >
    where
        F: FnMut() -> ElapsedTick,
    {
        self.start_governed(
            config, inputs, selected, evaluation, None, None, control, deadline, time,
        )
        .map(|(host, human, _, evaluator)| (host, human, evaluator))
    }

    /// Keep the original campaign, source and optional evaluator in the same
    /// acknowledged native owner. Recovery uses independently selected complete
    /// requirements; no contract is inferred from the stored journal.
    pub(super) fn start_governed<F>(
        &mut self,
        config: &Config,
        inputs: &Inputs,
        selected: GeneratedSourceProfile,
        evaluation: Option<&evaluation::Selection>,
        campaigns: Option<FileCampaignRequirement>,
        requirements: Option<&FileRecoveryRequirements>,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<
        (
            FileOversight,
            FileHumanReviewer,
            Option<FilePolicyGovernor>,
            Option<FileIndependentEvaluator>,
        ),
        String,
    >
    where
        F: FnMut() -> ElapsedTick,
    {
        let recovering = matches!(&self.selection.kind, Kind::Recover { .. });
        if requirements.is_some_and(|expected| expected.guards.campaigns != campaigns)
            || requirements.is_some() != (campaigns.is_some() && recovering)
        {
            return Err("native topology governance requires its exact selected creation or recovery contract".into());
        }
        match &self.selection.kind {
            Kind::Create(selection) => {
                let mut checkpoint = || {
                    if control.recovery_boundary(deadline, time)? {
                        return Err("native topology intake interrupted before a durable owner; no Stop acknowledged".into());
                    }
                    Ok(())
                };
                let mut prepared = selection.clone().prepare(config, &mut checkpoint)?;
                let output = prepared.take_output().ok_or(USAGE)?;
                let graph = prepared.loaded().graph().clone();
                let (host, roles) = match (evaluation, campaigns) {
                    (Some(evaluation), campaigns) => {
                        let mut complete = evaluation.creation_config()?;
                        if let Some(campaigns) = campaigns {
                            complete = complete.with_campaigns(campaigns).map_err(debug)?;
                        }
                        FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                            &config.store,
                            config.profile.clone(),
                            inputs.decoder.clone(),
                            inputs.tokenizer.clone(),
                            selected,
                            complete,
                            graph,
                        )
                    }
                    (None, Some(campaigns)) => {
                        FileOversight::create_mediated_generated_text_stream_from_source_governed(
                            &config.store,
                            config.profile.clone(),
                            inputs.decoder.clone(),
                            inputs.tokenizer.clone(),
                            selected,
                            campaigns,
                            graph,
                        )
                    }
                    (None, None) => {
                        FileOversight::create_mediated_generated_text_stream_from_source(
                            &config.store,
                            config.profile.clone(),
                            inputs.decoder.clone(),
                            inputs.tokenizer.clone(),
                            selected,
                            graph,
                        )
                    }
                }
                .map_err(debug)?;
                self.source = Some(match prepared.bind(&host, roles.topology_observer) {
                    Ok(source) => source,
                    Err(error) => return self.history.retain(&host, Err(format!(
                        "{error}; original topology source could not be bound; no complete source checkpoint retained"))),
                });
                self.output = Some(output);
                Ok((
                    host,
                    roles.oversight.human,
                    roles.oversight.policy_governor,
                    roles.evaluator,
                ))
            }
            Kind::Recover { .. } => self.recover_governed(
                config,
                inputs,
                selected,
                evaluation,
                requirements,
                None,
                control,
                deadline,
                time,
            ),
        }
    }

    pub(super) fn recover<F>(
        &mut self,
        config: &Config,
        inputs: &Inputs,
        selected: GeneratedSourceProfile,
        evaluation: Option<&evaluation::Selection>,
        recorded: Option<(u64, Option<u64>)>,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<
        (
            FileOversight,
            FileHumanReviewer,
            Option<FileIndependentEvaluator>,
        ),
        String,
    >
    where
        F: FnMut() -> ElapsedTick,
    {
        self.recover_governed(
            config, inputs, selected, evaluation, None, recorded, control, deadline, time,
        )
        .map(|(host, human, _, evaluator)| (host, human, evaluator))
    }

    fn recover_governed<F>(
        &mut self,
        config: &Config,
        inputs: &Inputs,
        selected: GeneratedSourceProfile,
        evaluation: Option<&evaluation::Selection>,
        requirements: Option<&FileRecoveryRequirements>,
        recorded: Option<(u64, Option<u64>)>,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<
        (
            FileOversight,
            FileHumanReviewer,
            Option<FilePolicyGovernor>,
            Option<FileIndependentEvaluator>,
        ),
        String,
    >
    where
        F: FnMut() -> ElapsedTick,
    {
        let Kind::Recover { history, .. } = &self.selection.kind else {
            return Err(USAGE.into());
        };
        if recorded.is_some() != evaluation.is_some_and(evaluation::Selection::evaluate_only) {
            return Err("historical native evaluation requires one exact recorded request".into());
        }
        let saved = history.checkpoint().ok_or(USAGE)?;
        let (host, roles) = recovery::open_selected(
            config,
            inputs,
            selected,
            evaluation,
            requirements,
            recorded,
            history,
            self.history,
            &self.archive,
            control,
            deadline,
            time,
        )?;
        self.fence =
            Some(
                match roles
                    .topology_observer
                    .recovered_topology_checkpoint(&host, saved)
                {
                    Ok(checkpoint) => checkpoint,
                    Err(error) => return self.history.retain(
                        &host,
                        Err(format!(
                            "{}; acknowledged recovery Fence lacks a complete source checkpoint",
                            debug(error)
                        )),
                    ),
                },
            );
        self.observer = Some(roles.topology_observer);
        Ok((
            host,
            roles.oversight.human,
            roles.oversight.policy_governor,
            roles.evaluator,
        ))
    }

    /// The observer stays unbound for this entire historical session. Its
    /// original checkpoint authenticates the Fence, assessments and terminal
    /// suffix, preserving both the source identity and spent work.
    pub(super) fn capture_evaluation(&self, host: &FileOversight) -> Captured {
        let history = self
            .history
            .capture(host)
            .and_then(|saved| saved.ok_or(USAGE.into()));
        let topology = match (&self.selection.kind, &self.observer) {
            (Kind::Recover { history, .. }, Some(observer)) => {
                history.checkpoint().ok_or(USAGE.into()).and_then(|saved| {
                    observer
                        .evaluated_topology_checkpoint(host, saved)
                        .map_err(debug)
                })
            }
            _ => Err("historical evaluation lacks its original unbound topology observer".into()),
        };
        Captured::pair(history, topology)
    }

    /// Recorded requests never read next files or acquire a fresh source.
    /// Live work consumes the original observer and cumulative retained work.
    pub(super) fn bind_live<F>(
        &mut self,
        config: &Config,
        host: &mut FileOversight,
        human: &FileHumanReviewer,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<(), String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let Kind::Recover { selection, history } = &self.selection.kind else {
            return Ok(());
        };
        let mut stopping = false;
        let mut checkpoint = || {
            stopping = control.recovery_boundary(deadline, time)?;
            if stopping {
                return Err("a stop peer arrived before live source binding".into());
            }
            Ok(())
        };
        let next = selection.next(config, history.clone(), &mut checkpoint);
        if stopping {
            let mut message = control.stop_before_live(host, human, deadline, time);
            // The Stop moved the history on. Without this the retained pair would end at
            // the Fence and could not be exported together with the recorded Stop.
            if host.inspect().stop.is_some() {
                let stopped = match (&self.observer, history.checkpoint()) {
                    (Some(observer), Some(saved)) => observer
                        .evaluated_topology_checkpoint(host, saved)
                        .map_err(debug),
                    _ => Err("original native topology custody is missing".into()),
                };
                match stopped {
                    Ok(checkpoint) => self.fence = Some(checkpoint),
                    Err(error) => {
                        message.push_str("; terminal topology checkpoint capture failed: ");
                        message.push_str(&error);
                    }
                }
            }
            return Err(message);
        }
        let next = next?;
        let observer = self
            .observer
            .take()
            .ok_or("original native topology observer is missing")?;
        let (source, output) = next.bind(host, observer)?;
        self.source = Some(source);
        self.output = output;
        Ok(())
    }

    pub(super) fn attach(&mut self, driver: &mut FileSupervisedDriver) -> Result<(), String> {
        if let Some(source) = self.source.take() {
            let revision = driver.supervisor().host().map_err(debug)?.revision();
            if let Err(error) = driver.require_topology(revision, source) {
                self.source = Some(error.topology);
                return Err(debug(error.error));
            }
        }
        Ok(())
    }

    pub(super) fn capture(
        &self,
        host: &FileOversight,
        source: Option<&FileDriverTopology>,
    ) -> Captured {
        self.capture_selected(host, source, None)
    }

    /// The original live source may now expect a frozen successor selected
    /// before creation. Retain its actual declaration bytes without rereading
    /// either watched files or successor inputs, including after Stop/failure.
    pub(super) fn capture_selected(
        &self,
        host: &FileOversight,
        source: Option<&FileDriverTopology>,
        selected: Option<&super::operator::Selection>,
    ) -> Captured {
        let history = self
            .history
            .capture(host)
            .and_then(|saved| saved.ok_or(USAGE.into()));
        let topology = match (&self.output, source.or(self.source.as_ref())) {
            (Some(output), Some(source)) => match selected
                .and_then(|selected| selected.settings.topology_control.as_ref())
                .and_then(|control| control.retained_inputs(source.source().expected()))
            {
                Some((topology, inventory)) => {
                    source.checkpoint(host, topology, inventory).map_err(debug)
                }
                None => output.capture(host, Some(source)),
            },
            _ => self
                .fence
                .as_ref()
                .ok_or("missing retained native topology custody".into())
                .and_then(|saved| {
                    let now = host
                        .history_anchor_after(saved.history_anchor())
                        .map_err(debug)?;
                    if &now != saved.history_anchor() {
                        return Err("native owner advanced beyond its retained topology cut".into());
                    }
                    Ok(saved.clone())
                }),
        };
        Captured::pair(history, topology)
    }

    pub(super) fn finish_capture<T>(
        &self,
        captured: Captured,
        result: Result<T, String>,
    ) -> Result<T, String> {
        // Attempt both original destinations; one successful file cannot stand
        // in for a missing pair or cause publication/recovery to run again.
        let result = self
            .history
            .finish_capture(captured.history.map(Some), result);
        let source = captured
            .topology
            .and_then(|saved| self.archive.retain(&saved));
        match source {
            Ok(()) => result,
            Err(error) => Err(match result {
                Ok(_) => error,
                Err(original) => format!("{original}; {error}"),
            }),
        }
    }

    pub(super) fn retain<T>(
        &self,
        host: &FileOversight,
        result: Result<T, String>,
    ) -> Result<T, String> {
        self.finish_capture(self.capture(host, None), result)
    }

    pub(super) fn retain_driver<T>(
        &self,
        driver: &FileSupervisedDriver,
        result: Result<T, String>,
    ) -> Result<T, String> {
        match driver.supervisor().host() {
            Ok(host) => self.finish_capture(self.capture(&host, driver.topology()), result),
            Err(error) => Err(match result {
                Ok(_) => debug(error),
                Err(original) => format!(
                    "{original}; paired native custody unavailable: {}",
                    debug(error)
                ),
            }),
        }
    }
}

/// The driver performs its original final refresh after human approval as well.
/// This first check admits numerical work; it cannot replace that final check.
pub(super) fn certify<F>(
    driver: &mut FileSupervisedDriver,
    control: &mut Control,
    reviewer: &FileHumanReviewer,
    deadline: &Deadline,
    time: &mut F,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    if driver.topology().is_none() {
        return Ok(true);
    }
    if control.checkpoint(driver, reviewer, deadline, time)? {
        return Ok(false);
    }
    let before = time();
    deadline.check(before)?;
    {
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        let revision = host.revision();
        host.observe_time(revision, before).map_err(debug)?;
    }
    let revision = driver.supervisor().host().map_err(debug)?.revision();
    let report = driver.refresh_topology(revision).map_err(debug)?;
    let after = time();
    deadline.check(after)?;
    {
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        let revision = host.revision();
        host.observe_time(revision, after).map_err(debug)?;
    }
    if control.checkpoint(driver, reviewer, deadline, time)? {
        return Ok(false);
    }
    if report.refusal.is_some() || !matches!(report.checked, Some(Ok(CutCheck::Verified(_)))) {
        return Err("initial native topology was not certified by the original checker".into());
    }
    Ok(true)
}

pub(super) fn check_recorded(host: &FileOversight, request: u64) -> Result<(), String> {
    use fa_reference::action::{
        ActionState, consequence::delivery::persistent::requests::FileRequestDisposition,
    };
    if matches!(
        host.request_status(request).map_err(debug)?.disposition,
        FileRequestDisposition::Admitted {
            stage: ActionState::Dispatching | ActionState::Unknown,
            ..
        }
    ) {
        return Err("native topology receipt recovery cannot reconcile an unknown outcome; retain the exact Fence pair for explicit recovery".into());
    }
    Ok(())
}
