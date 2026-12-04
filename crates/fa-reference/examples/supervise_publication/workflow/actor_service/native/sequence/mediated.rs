//! A single source custodian spans every resident native release and handoff.
#[path = "mediated/governance.rs"]
mod governance;
pub(super) use governance::Paths as GovernancePaths;

use super::{Config, Entry, Mode, PeerProfile, Profile, PublicationProfile, anchors, profile};
use super::super::{anchors as native_history, evaluation as native_evaluation, operator, topology};
use fa_reference::action::ElapsedTick;
use std::{collections::BTreeSet, io::Write, path::{Path, PathBuf}};

pub(super) const USAGE: &str = "resident native topology requires --topology-profile PROFILE and --retain-history-anchor NEW_OUTPUT; recovery also requires --history-anchor INPUT and exactly one of --continue-generation or --after-message REQUEST; optional --andon SETTINGS and --evaluator-profile PEER require --evaluation-recovery FLOORS on recovery; independent governance requires --governor-profile GOVERNOR, --operator-profile OPERATOR and --tower-generation NONZERO, plus --recovery-requirements COMPLETE_INVENTORY on recovery; plain or simple witness publication only";

struct Options {
    profile: PathBuf,
    publication: Option<PathBuf>,
    history: native_history::Options,
    evaluation: Option<native_evaluation::Options>,
    governance: Option<GovernancePaths>,
    mode: Mode,
}

fn options(args: &[String], credibility: Option<&Path>) -> Result<Options, String> {
    if credibility.is_some() || args.len() < 8 || args.len() > 28
        || args.first().map(String::as_str) != Some("serve-native-generated")
        || args[1..4].iter().any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut remaining = args[..4].to_vec();
    let mut seen = BTreeSet::new();
    let (mut selected, mut input, mut output) = (None, None, None);
    let (mut accounting, mut evaluator, mut recovery) = (None, None, None);
    let (mut governor, mut operator, mut generation, mut requirements) = (None, None, None, None);
    let mut index = 4;
    while index < args.len() {
        let flag = args[index].as_str();
        if !seen.insert(flag) { return Err(USAGE.into()); }
        if flag == "--continue-generation" {
            index += 1;
            continue;
        }
        let value = args.get(index + 1).ok_or(USAGE)?;
        if value.is_empty() || value.starts_with("--") { return Err(USAGE.into()); }
        match flag {
            "--topology-profile" => selected = Some(PathBuf::from(value)),
            "--andon" => accounting = Some(PathBuf::from(value)),
            "--evaluator-profile" => evaluator = Some(PathBuf::from(value)),
            "--evaluation-recovery" => recovery = Some(PathBuf::from(value)),
            "--governor-profile" => governor = Some(PathBuf::from(value)),
            "--operator-profile" => operator = Some(PathBuf::from(value)),
            "--tower-generation" => {
                let number = value.parse::<u64>().map_err(|_| USAGE)?;
                if number == 0 || number.to_string() != *value { return Err(USAGE.into()); }
                generation = Some(number);
            }
            "--recovery-requirements" => requirements = Some(PathBuf::from(value)),
            "--history-anchor" => input = Some(value.clone()),
            "--retain-history-anchor" => output = Some(value.clone()),
            "--after-message" | "--publication-profile" => remaining.extend_from_slice(&args[index..index + 2]),
            _ => return Err(USAGE.into()),
        }
        index += 2;
    }
    let (publication, after) = profile::options(&remaining, None)?;
    let mode = if seen.contains("--continue-generation") {
        if after.is_some() { return Err(USAGE.into()); }
        Mode::ContinueGeneration
    } else { Mode::from_after(after) };
    if mode.is_recovery() != input.is_some() || output.is_none() { return Err(USAGE.into()); }
    let evaluation = match (accounting, evaluator) {
        (Some(settings), Some(peer)) if recovery.is_some() == mode.is_recovery() => {
            Some(native_evaluation::Options::live(settings, peer, recovery))
        }
        (None, None) if recovery.is_none() => None,
        _ => return Err(USAGE.into()),
    };
    let governance = match (governor, operator, generation) {
        (Some(governor), Some(operator), Some(generation))
            if requirements.is_some() == mode.is_recovery() =>
        {
            Some(GovernancePaths { governor, operator, generation, requirements })
        }
        (None, None, None) if requirements.is_none() => None,
        _ => return Err(USAGE.into()),
    };
    Ok(Options { profile: selected.ok_or(USAGE)?, publication, mode, evaluation, governance,
        history: native_history::Options::from_paths(input, output)? })
}

pub(super) struct Selection {
    topology: topology::Selection,
    history: native_history::Selection,
    evaluation: Option<native_evaluation::Selection>,
    governance: Option<governance::Selection>,
}

impl Selection {
    pub(super) fn read(config: &Config, path: &Path, mode: Mode, history: native_history::Selection,
        publication: Option<&PublicationProfile>) -> Result<Self, String>
    {
        let topology = topology::Selection::read(config, path, mode.is_recovery(),
            Some(&history), publication)?;
        Ok(Self { topology, history, evaluation: None, governance: None })
    }

    pub(super) fn select_governance(&mut self, config: &Config, paths: GovernancePaths)
        -> Result<(), String>
    {
        if self.governance.is_some() { return Err("native topology governance already selected".into()); }
        self.governance = Some(governance::Selection::read(paths, config, self)?);
        Ok(())
    }

    pub(super) fn select_evaluation(&mut self, config: &Config, options: native_evaluation::Options)
        -> Result<(), String>
    {
        let evaluation = options.load(config, |peer, inputs| {
            let mut forbidden = vec![operator::resolve(&config.store)?, operator::resolve(config.source.path())?,
                operator::resolve(peer.socket_path())?];
            self.history.check_files(inputs)?;
            for input in inputs {
                let path = operator::resolve(input)?;
                if forbidden.iter().any(|other| path.starts_with(other) || other.starts_with(&path)) {
                    return Err("resident topology accounting requires separate contracts, evidence and evaluator custody".into());
                }
                forbidden.push(path);
            }
            let mut paths: Vec<_> = inputs.iter().map(PathBuf::as_path).collect();
            paths.push(peer.socket_path());
            if let Some(governance) = &self.governance { governance.check_files(&paths)?; }
            self.topology.check_files(&paths)
        })?;
        self.topology.check_evaluation(&evaluation)?;
        if let Some(governance) = &self.governance {
            governance.check_evaluation(&evaluation)?;
        }
        self.evaluation = Some(evaluation);
        Ok(())
    }

    pub(super) fn check_files(&self, paths: &[&Path]) -> Result<(), String> {
        if let Some(governance) = &self.governance { governance.check_files(paths)?; }
        if let Some(evaluation) = &self.evaluation {
            evaluation.check_topology_paths(paths)?;
        }
        self.topology.check_files(paths)?;
        self.history.check_files(&paths.iter().map(|p| p.to_path_buf()).collect::<Vec<_>>())
    }

    pub(super) fn retention(&self, config: &Config) -> Result<anchors::Retention<'_>, String> {
        let custody = topology::Custody::admit(config, &self.topology, Some(&self.history))?;
        Ok(anchors::Retention::mediated(custody, self.evaluation.as_ref()))
    }

    pub(super) fn check_actor(&self, config: &Config, actor: &Profile, peers: &PeerProfile, mode: Mode, publication: Option<&PublicationProfile>)
        -> Result<(), String>
    {
        self.topology.check(config, actor, peers, Some(&self.history))?;
        if let Some(governance) = &self.governance {
            governance.check_actor(config, actor, peers, mode, self)?;
        }
        if let Some(evaluation) = &self.evaluation {
            evaluation.check(config, actor, peers, (None, None, Some(&self.history)),
                (mode.is_recovery(), publication, None))?;
        }
        let endpoints = [actor.socket.clone(), peers.socket(actor.request),
            crate::workflow::control::socket_path(peers, actor.request)];
        if let Some(evaluation) = &self.evaluation {
            let paths = endpoints.iter().map(PathBuf::as_path).collect::<Vec<_>>();
            evaluation.check_topology_paths(&paths)?;
            if let Some(publication) = publication {
                let inputs = publication.input_paths().iter().map(PathBuf::as_path).collect::<Vec<_>>();
                evaluation.check_topology_paths(&inputs)?;
            }
        }
        let resolved = endpoints.iter().map(|path| operator::resolve(path)).collect::<Result<Vec<_>, _>>()?;
        for path in self.topology.input_paths() {
            let input = operator::resolve(path)?;
            if resolved.iter().any(|ep| input.starts_with(ep) || ep.starts_with(&input)) {
                return Err("native topology input overlaps a resident service endpoint".into());
            }
        }
        self.history.check_files(&endpoints)
    }
}

pub(super) fn command<F>(args: &[String], credibility: Option<&Path>, time: F, output: &mut impl Write)
    -> Result<(), String>
where F: FnMut() -> ElapsedTick {
    let options = options(args, credibility)?;
    let config = Config::read(Path::new(&args[1]))?;
    let peers = PeerProfile::read(Path::new(&args[3]))?;
    let publication = options.publication.as_deref().map(PublicationProfile::read).transpose()?;
    let history = options.history.admit(&config, options.mode.is_recovery())?.ok_or(USAGE)?;
    let mut files = args[1..4].iter().map(Path::new).collect::<Vec<_>>();
    files.extend(options.publication.as_deref());
    files.push(&options.profile);
    history.check_files(&files.iter().map(|p| p.to_path_buf()).collect::<Vec<_>>())?;
    let mut selected = Selection::read(&config, &options.profile, options.mode, history, publication.as_ref())?;
    if let Some(governance) = options.governance {
        selected.select_governance(&config, governance)?;
    }
    if let Some(evaluation) = options.evaluation {
        selected.select_evaluation(&config, evaluation)?;
    }
    selected.check_files(&files)?;
    if let Some(publication) = &publication {
        let inputs = publication.input_paths().iter().map(PathBuf::as_path).collect::<Vec<_>>();
        selected.check_files(&inputs)?;
    }
    let governance = selected.governance.as_ref();
    let (entries, _) = profile::load_selected_services(
        Path::new(&args[2]), &config, &peers, options.mode,
        governance.map(|selected| &selected.operator), None, None,
        governance.map(|selected| &selected.governor),
        governance.and_then(|selected| selected.paths.requirements.as_deref()), None,
        &[], Some(&selected),
    )?;
    run(config, entries, &peers, publication.as_ref(), options.mode, &selected, time, output)
}

pub(super) fn run<F>(config: Config, entries: Vec<Entry>, peers: &PeerProfile,
    publication: Option<&PublicationProfile>, mode: Mode, selected: &Selection,
    time: F, output: &mut impl Write) -> Result<(), String>
where F: FnMut() -> ElapsedTick {
    selected.topology.check_mode(mode.is_recovery())?;
    publication.map(PublicationProfile::simple_limits).transpose()?;
    for entry in &entries {
        if entry.precheck.is_some() { return Err(USAGE.into()); }
        selected.check_actor(&config, &entry.actor, peers, mode, publication)?;
    }
    let governance = selected.governance.as_ref();
    let first = entries.first().ok_or(USAGE)?;
    let requirements = governance.and_then(|selected| selected.requirements.as_ref())
        .map(|requirements| requirements.requirements(&config, &first.inputs));
    let mut retention = selected.retention(&config)?;
    let result = super::run_retained(
        config, entries, peers, publication,
        (mode, governance.map(|selected| &selected.operator)), None, None,
        governance.map(|selected| &selected.governor), requirements.as_ref(), None,
        &mut retention, time, output,
    );
    retention.finish(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topology_governance_requires_complete_independent_role_selection_and_recovery_inventory() {
        let args = ["serve-native-generated", "config", "sequence", "reviewer",
            "--topology-profile", "source", "--retain-history-anchor", "new-history"]
            .map(str::to_owned).to_vec();
        let role = ["--governor-profile", "governor", "--operator-profile", "operator",
            "--tower-generation", "61"].map(str::to_owned);
        let mut create = args.clone();
        create.extend(role.clone());
        let selected = options(&create, None).unwrap();
        assert_eq!(selected.mode, Mode::Create);
        assert_eq!(selected.governance.unwrap().generation, 61);

        for recovery in [vec!["--after-message", "92"], vec!["--continue-generation"]] {
            let mut selected = create.clone();
            selected.extend(recovery.into_iter().map(str::to_owned));
            selected.extend(["--history-anchor", "old-history"].map(str::to_owned));
            assert!(options(&selected, None).is_err(), "inventory must be independent");
            selected.extend(["--recovery-requirements", "complete-inventory"].map(str::to_owned));
            assert!(options(&selected, None).unwrap().governance.is_some());
            selected.extend(["--andon", "accounting", "--evaluator-profile", "evaluator"]
                .map(str::to_owned));
            assert!(options(&selected, None).is_err(), "evaluation retains its own floors");
            selected.extend(["--evaluation-recovery", "evaluation-floors",
                "--publication-profile", "simple-witness"].map(str::to_owned));
            let selected = options(&selected, None).unwrap();
            assert!(selected.governance.is_some());
            assert!(selected.evaluation.is_some());
            assert!(selected.publication.is_some());
        }
        for omitted in [0, 2, 4] {
            let mut selected = args.clone();
            selected.extend(role.iter().enumerate()
                .filter(|(index, _)| *index != omitted && *index != omitted + 1)
                .map(|(_, value)| value.clone()));
            assert!(options(&selected, None).is_err());
        }
        for generation in ["0", "061", "+61", "18446744073709551616"] {
            let mut selected = create.clone();
            *selected.last_mut().unwrap() = generation.to_owned();
            assert!(options(&selected, None).is_err());
        }
        for extra in [
            vec!["--recovery-requirements", "unexpected"],
            vec!["--governor-profile", "another"],
            vec!["--precheck-profile", "unexpected"],
        ] {
            let mut selected = create.clone();
            selected.extend(extra.into_iter().map(str::to_owned));
            assert!(options(&selected, None).is_err());
        }
        assert!(options(&create, Some(Path::new("credibility"))).is_err());
    }

    #[test]
    fn topology_selection_requires_exact_history_and_a_single_resident_start_mode() {
        let args = ["serve-native-generated", "config", "sequence", "reviewer",
            "--topology-profile", "source", "--retain-history-anchor", "new-history"].map(str::to_owned);
        assert_eq!(options(&args, None).unwrap().mode, Mode::Create);
        for (flags, mode) in [
            (vec!["--history-anchor", "old", "--continue-generation"], Mode::ContinueGeneration),
            (vec!["--after-message", "91", "--history-anchor", "old"], Mode::AfterMessage(91)),
        ] {
            let mut selected = args.to_vec();
            selected.extend(flags.into_iter().map(str::to_owned));
            assert_eq!(options(&selected, None).unwrap().mode, mode);
        }
        for flags in [
            vec!["--history-anchor", "old"], vec!["--after-message", "91"],
            vec!["--continue-generation"], vec!["--history-anchor", "old", "--after-message", "01"],
            vec!["--continue-generation", "--history-anchor", "old", "--after-message", "91"],
            vec!["--evaluator-profile", "peer"], vec!["--operator-profile", "peer"],
            vec!["--topology-profile", "another"],
        ] {
            let mut selected = args.to_vec();
            selected.extend(flags.into_iter().map(str::to_owned));
            assert!(options(&selected, None).is_err());
        }
        assert!(options(&args[..6], None).is_err());

        let mut evaluated = args.to_vec();
        evaluated.extend(["--andon", "accounting", "--evaluator-profile", "auditor"].map(str::to_owned));
        assert!(options(&evaluated, None).unwrap().evaluation.is_some());
        for start in [vec!["--after-message", "91"], vec!["--continue-generation"]] {
            let mut selected = evaluated.clone();
            selected.extend(start.into_iter().map(str::to_owned));
            selected.extend(["--history-anchor", "previous"].map(str::to_owned));
            assert!(options(&selected, None).is_err());
            selected.extend(["--evaluation-recovery", "floors"].map(str::to_owned));
            assert!(options(&selected, None).unwrap().evaluation.is_some());
        }
        evaluated.extend(["--evaluation-recovery", "unexpected"].map(str::to_owned));
        assert!(options(&evaluated, None).is_err());
    }
}
