//! A single source custodian spans every resident native release and handoff.
use super::{Config, Entry, Mode, PeerProfile, Profile, PublicationProfile, anchors, profile};
use super::super::{anchors as native_history, operator, topology};
use fa_reference::action::ElapsedTick;
use std::{collections::BTreeSet, io::Write, path::{Path, PathBuf}};

pub(super) const USAGE: &str = "resident native topology requires --topology-profile PROFILE and --retain-history-anchor NEW_OUTPUT; recovery also requires --history-anchor INPUT and exactly one of --continue-generation or --after-message REQUEST; plain or simple witness publication only";

struct Options {
    profile: PathBuf,
    publication: Option<PathBuf>,
    history: native_history::Options,
    mode: Mode,
}

fn options(args: &[String], credibility: Option<&Path>) -> Result<Options, String> {
    if credibility.is_some() || args.len() < 8 || args.len() > 14
        || args.first().map(String::as_str) != Some("serve-native-generated")
        || args[1..4].iter().any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut remaining = args[..4].to_vec();
    let mut seen = BTreeSet::new();
    let (mut selected, mut input, mut output) = (None, None, None);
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
    Ok(Options { profile: selected.ok_or(USAGE)?, publication, mode,
        history: native_history::Options::from_paths(input, output)? })
}

pub(super) struct Selection {
    topology: topology::Selection,
    history: native_history::Selection,
}

impl Selection {
    pub(super) fn read(config: &Config, path: &Path, mode: Mode, history: native_history::Selection,
        publication: Option<&PublicationProfile>) -> Result<Self, String>
    {
        let topology = topology::Selection::read(config, path, mode.is_recovery(),
            Some(&history), publication)?;
        Ok(Self { topology, history })
    }

    pub(super) fn check_files(&self, paths: &[&Path]) -> Result<(), String> {
        self.topology.check_files(paths)?;
        self.history.check_files(&paths.iter().map(|p| p.to_path_buf()).collect::<Vec<_>>())
    }

    pub(super) fn check_actor(&self, config: &Config, actor: &Profile, peers: &PeerProfile)
        -> Result<(), String>
    {
        self.topology.check(config, actor, peers, Some(&self.history))?;
        let endpoints = [actor.socket.clone(), peers.socket(actor.request),
            crate::workflow::control::socket_path(peers, actor.request)];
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
    let selected = Selection::read(&config, &options.profile, options.mode, history, publication.as_ref())?;
    selected.check_files(&files)?;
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
        selected.check_actor(&config, &entry.actor, peers)?;
    }
    let custody = topology::Custody::admit(&config, &selected.topology, Some(&selected.history))?;
    let mut retention = anchors::Retention::mediated(custody);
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
    }
}
