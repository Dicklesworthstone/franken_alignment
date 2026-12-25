//! Frozen independent successor declarations for the original topology source.
//! Client profile decoding reads no topology assets; host admission freezes them
//! once before owner/listener startup, then the native source owns all fresh I/O.
use super::{Config, Fields, Json, Path, PathBuf, debug, read_regular};
use fa_reference::action::consequence::activation::tensor::kv::decoder::sampling::monitored::MAX_GENERATION_TOKENS;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    MAX_TOPOLOGY_CONTROL_QUERIES, MAX_TOPOLOGY_CONTROL_SELECTIONS,
};
use fa_reference::perimeter_inventory::{
    MAX_INVENTORY_BYTES,
    topology::{LoadedAuthorityTopology, MAX_TOPOLOGY_BYTES},
};
use std::{cell::OnceCell, collections::BTreeSet, fs, os::unix::fs::MetadataExt, path::Component};

#[derive(Clone, Debug)]
struct Successor {
    id: u64,
    topology: PathBuf,
    inventory: PathBuf,
}

#[derive(Clone, Debug)]
struct FrozenTopology {
    id: u64,
    loaded: LoadedAuthorityTopology,
    topology: Vec<u8>,
    inventory: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) struct TopologyControlSettings {
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) pause_after_sampled_draws: u64,
    successors: Vec<Successor>,
    authority: String,
    prepared: OnceCell<Vec<FrozenTopology>>,
}

impl TopologyControlSettings {
    pub(super) fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let queries = usize::try_from(fields.number("queries")?).map_err(debug)?;
        let operations = usize::try_from(fields.number("operations")?).map_err(debug)?;
        let pause_after_sampled_draws = fields.number("pause_after_sampled_draws")?;
        let authority = fields.text("authority")?;
        let Json::Array(values) = fields.take("successors")? else {
            return Err("topology successors must be a bounded array".into());
        };
        if values.len() > MAX_TOPOLOGY_CONTROL_SELECTIONS {
            return Err("too many independently selected topology successors".into());
        }
        let mut successors = Vec::with_capacity(values.len());
        for value in values {
            let mut selected = Fields::new(value)?;
            let id = selected.number("id")?;
            let topology = path(selected.text("topology_path")?)?;
            let inventory = path(selected.text("inventory_path")?)?;
            selected.end()?;
            successors.push(Successor {
                id,
                topology,
                inventory,
            });
        }
        fields.end()?;
        let selected = Self {
            queries,
            operations,
            pause_after_sampled_draws,
            successors,
            authority,
            prepared: OnceCell::new(),
        };
        selected.validate()?;
        Ok(selected)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        let mut paths = BTreeSet::new();
        if self.queries == 0
            || self.queries > MAX_TOPOLOGY_CONTROL_QUERIES
            || self.operations != 1
            || self.pause_after_sampled_draws > MAX_GENERATION_TOKENS as u64
            || self.successors.len() > MAX_TOPOLOGY_CONTROL_SELECTIONS
            || self.authority != "control_original_topology"
        {
            return Err("topology_control requires one finite original-source opportunity and explicit authority".into());
        }
        for successor in &self.successors {
            if successor.id == 0
                || !ids.insert(successor.id)
                || !paths.insert(successor.topology.clone())
                || !paths.insert(successor.inventory.clone())
            {
                return Err(
                    "topology successor identifiers and input paths must be distinct".into(),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn input_paths(&self) -> Vec<&Path> {
        self.successors
            .iter()
            .flat_map(|selected| [selected.topology.as_path(), selected.inventory.as_path()])
            .collect()
    }

    /// Recheck custody against every resident entry even after the declarations
    /// were frozen. Never reread changed files into an already selected grant.
    pub(crate) fn prepare(&self, config: &Config, protected: &[&Path]) -> Result<(), String> {
        self.validate()?;
        let store = resolved(&config.store)?;
        let protected = protected
            .iter()
            .map(|path| resolved(path))
            .collect::<Result<Vec<_>, _>>()?;
        let mut inodes = BTreeSet::new();
        for input in self.input_paths() {
            let canonical = fs::canonicalize(input).map_err(debug)?;
            if canonical.starts_with(&store) || protected.contains(&canonical) {
                return Err("topology successor inputs require separate custody outside the original store, sources, sockets and retained outputs".into());
            }
            let metadata = fs::symlink_metadata(input).map_err(debug)?;
            if !metadata.is_file()
                || metadata.file_type().is_symlink()
                || !inodes.insert((metadata.dev(), metadata.ino()))
            {
                return Err(
                    "topology successor inputs must be distinct regular files without aliases"
                        .into(),
                );
            }
            for reserved in &protected {
                if let Ok(other) = fs::metadata(reserved)
                    && (metadata.dev(), metadata.ino()) == (other.dev(), other.ino())
                {
                    return Err("topology successor input aliases original service custody".into());
                }
            }
        }
        if self.prepared.get().is_some() {
            return Ok(());
        }
        let mut prepared = Vec::with_capacity(self.successors.len());
        for successor in &self.successors {
            let topology = read_regular(&successor.topology, MAX_TOPOLOGY_BYTES)?;
            let inventory = read_regular(&successor.inventory, MAX_INVENTORY_BYTES)?;
            let loaded =
                LoadedAuthorityTopology::from_json_bytes(&topology, &inventory).map_err(debug)?;
            if loaded.graph().spec().scope != config.profile.delivery.scope
                || loaded.graph().spec().target != config.profile.delivery.target
            {
                return Err(
                    "topology successor must retain the original effect scope and target".into(),
                );
            }
            prepared.push(FrozenTopology {
                id: successor.id,
                loaded,
                topology,
                inventory,
            });
        }
        self.prepared
            .set(prepared)
            .map_err(|_| "topology successor declarations were already frozen".to_owned())
    }

    pub(crate) fn selections(&self) -> Result<Vec<(u64, LoadedAuthorityTopology)>, String> {
        self.prepared
            .get()
            .map(|entries| {
                entries
                    .iter()
                    .map(|entry| (entry.id, entry.loaded.clone()))
                    .collect()
            })
            .ok_or_else(|| {
                "topology control requires complete independent host admission before startup"
                    .into()
            })
    }

    /// Complete independently frozen declarations for the ACTUAL current source.
    /// This supplies checkpoint bytes only; the original native capture still
    /// checks exact expectations, source spending and acknowledged owner history.
    pub(crate) fn retained_inputs(
        &self,
        expected: &LoadedAuthorityTopology,
    ) -> Option<(&[u8], &[u8])> {
        self.prepared
            .get()?
            .iter()
            .find(|entry| &entry.loaded == expected)
            .map(|entry| (entry.topology.as_slice(), entry.inventory.as_slice()))
    }
}

fn path(value: String) -> Result<PathBuf, String> {
    let path = PathBuf::from(value);
    let normalized: PathBuf = path.components().collect();
    if !path.is_absolute()
        || path.file_name().is_none()
        || normalized.as_os_str() != path.as_os_str()
        || path.as_os_str().as_encoded_bytes().contains(&0)
        || path
            .components()
            .any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
    {
        return Err("topology successor paths must be absolute and normalized".into());
    }
    Ok(path)
}

fn resolved(path: &Path) -> Result<PathBuf, String> {
    match fs::canonicalize(path) {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent =
                fs::canonicalize(path.parent().ok_or("path needs a parent")?).map_err(debug)?;
            Ok(parent.join(path.file_name().ok_or("path needs a filename")?))
        }
        Err(error) => Err(debug(error)),
    }
}
