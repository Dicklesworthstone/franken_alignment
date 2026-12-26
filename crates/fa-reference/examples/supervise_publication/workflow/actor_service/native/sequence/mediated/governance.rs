//! Independently selected governance beside the original topology custodian.
//! These profiles bind roles, paths and recovery expectations, never approval.
use super::super::governor;
use super::{Config, Mode, PeerProfile, Profile, native_evaluation, operator};
use std::path::{Path, PathBuf};

pub(in super::super) struct Paths {
    pub governor: PathBuf,
    pub operator: PathBuf,
    pub generation: u64,
    pub requirements: Option<PathBuf>,
}

pub(super) struct Selection {
    pub(super) governor: governor::Settings,
    pub(super) operator: operator::Selection,
    pub(super) requirements: Option<governor::requirements::Selection>,
    pub(super) paths: Paths,
}

impl Selection {
    pub(super) fn read(
        paths: Paths,
        config: &Config,
        source: &super::Selection,
    ) -> Result<Self, String> {
        let governor = governor::Settings::read(&paths.governor)?;
        let operator =
            operator::Selection::read_mediated_governed(&paths.operator, paths.generation)?;
        let files = [paths.governor.as_path(), paths.operator.as_path()];
        source.check_files(&files)?;
        if let Some(path) = &paths.requirements {
            source.check_files(&[path.as_path()])?;
        }
        let endpoints = [
            governor.socket.as_path(),
            operator.settings.socket.as_path(),
        ];
        source.check_files(&endpoints)?;
        let selected = Self {
            governor,
            operator,
            requirements: paths
                .requirements
                .as_deref()
                .map(|path| governor::requirements::Selection::read(path, config))
                .transpose()?,
            paths,
        };
        selected.check_files(&source.topology.custody_paths())?;
        selected.check_files(&[config.source.path()])?;
        selected.check_files(&selected.input_paths())?;
        if let Some(control) = &selected.operator.settings.topology_control {
            source.history.check_files(
                &control
                    .input_paths()
                    .iter()
                    .map(|path| path.to_path_buf())
                    .collect::<Vec<_>>(),
            )?;
            let mut protected = source.topology.custody_paths();
            protected.extend(selected.input_paths());
            protected.extend([
                config.source.path(),
                selected.governor.socket.as_path(),
                selected.operator.settings.socket.as_path(),
            ]);
            protected.extend(source.history.output());
            selected.operator.check_topology_paths(&protected)?;
            control.prepare(config, &protected)?;
        }
        if let Some(evaluation) = &source.evaluation {
            selected.check_evaluation(evaluation)?;
        }
        Ok(selected)
    }

    fn input_paths(&self) -> Vec<&Path> {
        let mut paths = vec![self.paths.governor.as_path(), self.paths.operator.as_path()];
        paths.extend(self.paths.requirements.as_deref());
        paths
    }

    /// A later scheduled input cannot be replaced by an already bound service
    /// socket, including an ancestor/descendant alias resolved before startup.
    pub(super) fn check_files(&self, paths: &[&Path]) -> Result<(), String> {
        self.operator.check_topology_paths(paths)?;
        self.governor.check_custody_paths(paths)?;
        let endpoints = [
            operator::resolve(&self.governor.socket)?,
            operator::resolve(&self.operator.settings.socket)?,
        ];
        for path in paths {
            let path = operator::resolve(path)?;
            if endpoints
                .iter()
                .any(|endpoint| path.starts_with(endpoint) || endpoint.starts_with(&path))
            {
                return Err("native topology governance endpoints overlap selected source, input or archive custody".into());
            }
        }
        Ok(())
    }

    pub(super) fn check_evaluation(
        &self,
        evaluation: &native_evaluation::Selection,
    ) -> Result<(), String> {
        let mut paths = self.input_paths();
        paths.extend([
            self.governor.socket.as_path(),
            self.operator.settings.socket.as_path(),
        ]);
        if let Some(control) = &self.operator.settings.topology_control {
            paths.extend(control.input_paths());
        }
        evaluation.check_topology_paths(&paths)
    }

    pub(super) fn check_actor(
        &self,
        config: &Config,
        actor: &Profile,
        peers: &PeerProfile,
        mode: Mode,
        source: &super::Selection,
    ) -> Result<(), String> {
        if self.operator.is_topology_control() && mode == Mode::ContinueGeneration {
            return Err("native topology control requires creation or an explicit confirmed-Message recovery boundary".into());
        }
        governor::check_selected(
            Some(&self.governor),
            Some(&self.operator),
            mode,
            None,
            self.requirements.is_some(),
        )?;
        self.operator.check(config, actor, peers)?;
        source.history.check(
            config,
            &[(actor, None)],
            peers,
            Some(&self.operator),
            mode.is_recovery(),
        )?;
        source
            .history
            .check_files(std::slice::from_ref(&self.governor.socket))?;
        self.check_files(&source.topology.custody_paths())?;
        let endpoints = [
            actor.socket.clone(),
            peers.socket(actor.request),
            crate::workflow::control::socket_path(peers, actor.request),
        ];
        self.check_files(&endpoints.iter().map(PathBuf::as_path).collect::<Vec<_>>())?;
        let contracts = self.input_paths();
        for endpoint in &endpoints {
            let endpoint = operator::resolve(endpoint)?;
            for contract in &contracts {
                let contract = operator::resolve(contract)?;
                if endpoint.starts_with(&contract) || contract.starts_with(&endpoint) {
                    return Err("native governance contract overlaps a scheduled actor, reviewer or Stop endpoint".into());
                }
            }
        }
        if let Some(evaluation) = &source.evaluation {
            evaluation.check_governed_services(
                config,
                actor,
                peers,
                &self.operator,
                &self.governor,
            )?;
            self.check_evaluation(evaluation)?;
        }
        Ok(())
    }
}
