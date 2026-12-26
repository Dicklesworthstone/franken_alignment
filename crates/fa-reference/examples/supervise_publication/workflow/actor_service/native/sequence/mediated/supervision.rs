//! Finite independent supervision on the same resident topology owner.
//! Admission reserves every future input and endpoint before numerical reads.
use super::{
    Config, Mode, PeerProfile, Profile, PublicationProfile, Selection, exact_precheck, operator,
};
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub(super) struct Standalone {
    pub(super) path: PathBuf,
    pub(super) selected: operator::Selection,
}

impl Standalone {
    pub(super) fn read(
        config: &Config,
        path: &Path,
        generation: u64,
        source: &Selection,
    ) -> Result<Self, String> {
        source.check_files(&[path])?;
        let selected = operator::Selection::read_mediated(path, generation)?;
        source.topology.check_resident_services(
            Some(&selected),
            None,
            source.evaluation.as_ref(),
        )?;
        let endpoint = selected.settings.socket.as_path();
        source.check_files(&[endpoint])?;
        let mut inputs = source.custody_inputs(config, None);
        inputs.push(path);
        check_endpoint_inputs(std::slice::from_ref(&selected.settings.socket), &inputs)?;
        if let Some(control) = &selected.settings.topology_control {
            inputs.push(endpoint);
            source.check_files(&control.input_paths())?;
            selected.check_topology_paths(&inputs)?;
            control.prepare(config, &inputs)?;
        }
        Ok(Self {
            path: path.to_path_buf(),
            selected,
        })
    }

    pub(super) fn check_files(&self, paths: &[&Path]) -> Result<(), String> {
        self.selected.check_topology_paths(paths)?;
        check_endpoint_inputs(std::slice::from_ref(&self.selected.settings.socket), paths)
    }
}

impl Selection {
    fn custody_inputs<'a>(
        &'a self,
        config: &'a Config,
        publication: Option<&'a PublicationProfile>,
    ) -> Vec<&'a Path> {
        let mut inputs = self.topology.custody_paths();
        inputs.extend(self.history.custody_paths());
        inputs.extend([config.store.as_path(), config.source.path()]);
        inputs.extend(self.inputs.iter().map(PathBuf::as_path));
        inputs.extend(self.credibility.as_deref());
        if let Some(operator) = &self.operator {
            inputs.push(&operator.path);
            if let Some(control) = &operator.selected.settings.topology_control {
                inputs.extend(control.input_paths());
            }
        }
        if let Some(governance) = &self.governance {
            inputs.extend([
                governance.paths.governor.as_path(),
                governance.paths.operator.as_path(),
            ]);
            inputs.extend(governance.paths.requirements.as_deref());
        }
        if let Some(publication) = publication {
            inputs.extend(publication.input_paths().iter().map(PathBuf::as_path));
        }
        inputs
    }

    /// The loader supplies every declared schedule input; direct callers still
    /// validate all original custody and service endpoints before any clock.
    pub(in super::super) fn check_schedule(
        &self,
        config: &Config,
        entries: &[(&Profile, Option<&exact_precheck::Selection>)],
        peers: &PeerProfile,
        mode: Mode,
        publication: Option<&PublicationProfile>,
        inputs: &[&Path],
    ) -> Result<(), String> {
        self.check_files(inputs)?;
        self.history.check(
            config,
            entries,
            peers,
            self.selected_operator(),
            mode.is_recovery(),
        )?;
        let mut endpoints = Vec::new();
        if let Some(operator) = self.selected_operator() {
            endpoints.push(operator.settings.socket.clone());
        }
        if let Some(governance) = &self.governance {
            endpoints.push(governance.governor.socket.clone());
        }
        if let Some(evaluation) = &self.evaluation {
            endpoints.push(evaluation.peer.socket_path().to_path_buf());
        }
        for (actor, precheck) in entries {
            self.check_actor_services(config, actor, peers, mode, publication, *precheck)?;
            endpoints.extend([
                actor.socket.clone(),
                peers.socket(actor.request),
                crate::workflow::control::socket_path(peers, actor.request),
            ]);
            if let Some(precheck) = precheck {
                endpoints.push(precheck.settings.socket_path().to_path_buf());
            }
        }
        for index in 0..endpoints.len() {
            let earlier = endpoints[..index]
                .iter()
                .map(PathBuf::as_path)
                .collect::<Vec<_>>();
            check_endpoint_inputs(&endpoints[index..index + 1], &earlier)?;
        }
        let mut protected = self.custody_inputs(config, publication);
        protected.extend_from_slice(inputs);
        check_endpoint_inputs(&endpoints, &protected)
    }
}

/// Canonical parents protect future names; inode equality also protects a
/// retained source/archive reached through a different existing hard link.
/// Neither a selected input nor its ancestor can become a service listener.
pub(in super::super) fn check_endpoint_inputs(
    endpoints: &[PathBuf],
    inputs: &[&Path],
) -> Result<(), String> {
    for endpoint in endpoints {
        let endpoint = operator::resolve(endpoint)?;
        let identity = match fs::metadata(&endpoint) {
            Ok(metadata) => Some((metadata.dev(), metadata.ino())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(super::super::super::debug(error)),
        };
        for path in inputs {
            let path = operator::resolve(path)?;
            let aliases_inode = match fs::metadata(&path) {
                Ok(metadata) => identity == Some((metadata.dev(), metadata.ino())),
                Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                Err(error) => return Err(super::super::super::debug(error)),
            };
            if endpoint.starts_with(&path) || path.starts_with(&endpoint) || aliases_inode {
                return Err("resident native supervision endpoint aliases selected input or original history/source custody".into());
            }
        }
    }
    Ok(())
}
