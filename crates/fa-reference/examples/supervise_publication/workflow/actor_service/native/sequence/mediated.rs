//! A single source custodian spans every resident native release and handoff.
use super::{Config, Entry, Mode, PeerProfile, Profile, PublicationProfile, anchors, profile};
use super::super::{anchors as native_history, evaluation as native_evaluation, operator, topology};
use fa_reference::action::ElapsedTick;
use std::{collections::BTreeSet, io::Write, path::{Path, PathBuf}};

pub(super) const USAGE: &str = "resident native topology requires --topology-profile PROFILE and --retain-history-anchor NEW_OUTPUT; recovery also requires --history-anchor INPUT and exactly one of --continue-generation or --after-message REQUEST; optional --andon SETTINGS and --evaluator-profile PEER require --evaluation-recovery FLOORS on recovery; plain or simple witness publication only";

struct Options {
    profile: PathBuf,
    publication: Option<PathBuf>,
    history: native_history::Options,
    evaluation: Option<native_evaluation::Options>,
    mode: Mode,
}

fn options(args: &[String], credibility: Option<&Path>) -> Result<Options, String> {
    if credibility.is_some() || args.len() < 8 || args.len() > 20
        || args.first().map(String::as_str) != Some("serve-native-generated")
        || args[1..4].iter().any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut remaining = args[..4].to_vec();
    let mut seen = BTreeSet::new();
    let (mut selected, mut input, mut output) = (None, None, None);
    let (mut accounting, mut evaluator, mut recovery) = (None, None, None);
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
    Ok(Options { profile: selected.ok_or(USAGE)?, publication, mode, evaluation,
        history: native_history::Options::from_paths(input, output)? })
}

pub(super) struct Selection {
    topology: topology::Selection,
    history: native_history::Selection,
    evaluation: Option<native_evaluation::Selection>,
}

impl Selection {
    pub(super) fn read(config: &Config, path: &Path, mode: Mode, history: native_history::Selection,
        publication: Option<&PublicationProfile>) -> Result<Self, String>
    {
        let topology = topology::Selection::read(config, path, mode.is_recovery(),
            Some(&history), publication)?;
        Ok(Self { topology, history, evaluation: None })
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
            self.topology.check_files(&paths)
        })?;
        self.topology.check_evaluation(&evaluation)?;
        self.evaluation = Some(evaluation);
        Ok(())
    }

    pub(super) fn check_files(&self, paths: &[&Path]) -> Result<(), String> {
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
    if let Some(evaluation) = options.evaluation {
        selected.select_evaluation(&config, evaluation)?;
    }
    selected.check_files(&files)?;
    if let Some(publication) = &publication {
        let inputs = publication.input_paths().iter().map(PathBuf::as_path).collect::<Vec<_>>();
        selected.check_files(&inputs)?;
    }
    let (entries, _) = profile::load_selected_services(
        Path::new(&args[2]), &config, &peers, options.mode, None, None, None, None, None, None,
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
    let mut retention = selected.retention(&config)?;
    let result = super::run_retained(
        config, entries, peers, publication, (mode, None), None, None, None, None, None,
        &mut retention, time, output,
    );
    retention.finish(result)
}

#[cfg(test)]
mod tests {
    use super::*;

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
