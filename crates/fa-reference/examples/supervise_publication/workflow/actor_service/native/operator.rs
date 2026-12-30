//! Explicit operator selection for the original native-text service.
//! The actor keeps its source-only wire; this endpoint owns separate finite
//! observation/control grants and never carries caller-supplied message bytes.

use super::super::operator as shared;
use super::{
    Config, Deadline, FileGeneratedTextActorPort, FileSupervisedDriver, PeerProfile, Profile,
};
use crate::workflow::actor_service::operator::OperatorOption;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const USAGE: &str = "native text operator selection requires paired --operator-profile PATH --tower-generation NONZERO alongside --native-text RECIPE; only native create/open, checked forms and explicit open continuation/finish are supported";

/// Validate the entire selected native grammar before other option parsers can
/// remove a conflicting mode. Preserve the original grammar when unselected.
pub(super) fn take_option(args: &[String]) -> Result<OperatorOption, String> {
    if !args
        .iter()
        .any(|value| matches!(value.as_str(), "--operator-profile" | "--tower-generation"))
    {
        return Ok((args.to_vec(), None));
    }
    let (open, checked) = match args.first().map(String::as_str) {
        Some("serve-create") => (false, false),
        Some("serve-open") => (true, false),
        Some("serve-create-checked") => (false, true),
        Some("serve-open-checked") => (true, true),
        _ => return Err(USAGE.into()),
    };
    let positional = if checked { 5 } else { 4 };
    if args.len() < positional + 6
        || (args.len() - positional) % 2 != 0
        || args[1..positional]
            .iter()
            .any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut native = None;
    let mut profile = None;
    let mut generation = None;
    let mut continuation = None;
    for pair in args[positional..].chunks_exact(2) {
        if pair[1].is_empty() || pair[1].starts_with("--") {
            return Err(USAGE.into());
        }
        match pair[0].as_str() {
            "--native-text" if native.is_none() => native = Some(pair[1].clone()),
            "--operator-profile" if profile.is_none() => profile = Some(PathBuf::from(&pair[1])),
            "--tower-generation" if generation.is_none() => {
                let value = &pair[1];
                if value.len() > 20
                    || value.starts_with('0')
                    || !value.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(USAGE.into());
                }
                generation = Some(value.parse::<u64>().map_err(|_| USAGE.to_owned())?);
            }
            "--after-message" | "--finish-after-message" if open && continuation.is_none() => {
                continuation = Some(pair.to_vec());
            }
            _ => return Err(USAGE.into()),
        }
    }
    let mut remaining = args[..positional].to_vec();
    remaining.extend(["--native-text".to_owned(), native.ok_or(USAGE)?]);
    if let Some(continuation) = continuation {
        remaining.extend(continuation);
    }
    Ok((
        remaining,
        Some((profile.ok_or(USAGE)?, generation.ok_or(USAGE)?)),
    ))
}

pub(super) struct Selection {
    pub(super) settings: shared::Settings,
    pub(super) generation: u64,
    governed: bool,
    topology_control: bool,
    stream_reset: bool,
}

impl Selection {
    pub(super) fn new(settings: shared::Settings, generation: u64) -> Result<Self, String> {
        if generation == 0 {
            return Err(USAGE.into());
        }
        settings.check_generated_operator()?;
        Ok(Self {
            settings,
            generation,
            governed: false,
            topology_control: false,
            stream_reset: false,
        })
    }

    pub(super) fn new_governed(
        settings: shared::Settings,
        generation: u64,
    ) -> Result<Self, String> {
        if generation == 0 {
            return Err(USAGE.into());
        }
        settings.check_governed_generated_operator()?;
        Ok(Self {
            settings,
            generation,
            governed: true,
            topology_control: false,
            stream_reset: false,
        })
    }

    /// Only the explicitly selected resident mediated Message opens this opportunity.
    /// Ordinary native constructors continue to reject topology-control grants.
    pub(super) fn new_topology(
        settings: shared::Settings,
        generation: u64,
    ) -> Result<Self, String> {
        if generation == 0 || settings.topology_control.is_none() {
            return Err("native topology control requires its complete explicit selection".into());
        }
        settings.check_generated_topology_operator()?;
        Ok(Self {
            settings,
            generation,
            governed: false,
            topology_control: true,
            stream_reset: false,
        })
    }

    /// Campaign-governed control retains its separate promotion payment and
    /// governor custody; the independent constructor cannot supply either.
    pub(super) fn new_governed_topology(
        settings: shared::Settings,
        generation: u64,
    ) -> Result<Self, String> {
        if generation == 0 || settings.topology_control.is_none() {
            return Err("native topology control requires its complete explicit selection".into());
        }
        settings.check_governed_generated_topology_operator()?;
        Ok(Self {
            settings,
            generation,
            governed: true,
            topology_control: true,
            stream_reset: false,
        })
    }

    pub(super) fn is_topology_control(&self) -> bool {
        self.topology_control
    }

    /// Only the explicit same-owner reset-to-new-Message lifecycle admits this
    /// grant. Ordinary native constructors retain their original exclusions.
    pub(super) fn new_stream_reset(
        settings: shared::Settings,
        generation: u64,
    ) -> Result<Self, String> {
        if generation == 0 {
            return Err(USAGE.into());
        }
        settings.check_generated_stream_reset_operator()?;
        Ok(Self {
            settings,
            generation,
            governed: false,
            topology_control: false,
            stream_reset: true,
        })
    }

    pub(super) fn is_stream_reset(&self) -> bool {
        self.stream_reset
    }

    pub(super) fn read_stream_reset(path: &Path, generation: u64) -> Result<Self, String> {
        Self::new_stream_reset(shared::Settings::read(path)?, generation)
    }

    pub(super) fn is_governed(&self) -> bool {
        self.governed
    }

    pub(super) fn read(path: &Path, generation: u64) -> Result<Self, String> {
        Self::new(shared::Settings::read(path)?, generation)
    }

    pub(super) fn read_governed(path: &Path, generation: u64) -> Result<Self, String> {
        Self::new_governed(shared::Settings::read(path)?, generation)
    }

    pub(super) fn read_mediated(path: &Path, generation: u64) -> Result<Self, String> {
        let settings = shared::Settings::read(path)?;
        if settings.topology_control.is_some() {
            Self::new_topology(settings, generation)
        } else {
            Self::new(settings, generation)
        }
    }

    pub(super) fn read_mediated_governed(path: &Path, generation: u64) -> Result<Self, String> {
        let settings = shared::Settings::read(path)?;
        if settings.topology_control.is_some() {
            Self::new_governed_topology(settings, generation)
        } else {
            Self::new_governed(settings, generation)
        }
    }

    /// Delayed numerical/configuration inputs must remain separate from every
    /// frozen successor, including hard links and future endpoint aliases.
    pub(super) fn check_topology_paths(&self, paths: &[&Path]) -> Result<(), String> {
        let Some(control) = &self.settings.topology_control else {
            return Ok(());
        };
        for input in control.input_paths() {
            let input = resolve(input)?;
            let metadata = std::fs::metadata(&input).map_err(super::debug)?;
            for path in paths {
                let path = resolve(path)?;
                if input.starts_with(&path)
                    || path.starts_with(&input)
                    || std::fs::metadata(&path).is_ok_and(|other| {
                        (metadata.dev(), metadata.ino()) == (other.dev(), other.ino())
                    })
                {
                    return Err("native topology successor input aliases selected source, input, archive or endpoint custody".into());
                }
            }
        }
        Ok(())
    }

    /// Check audience and all endpoint/source/store aliases before the first
    /// clock, numerical asset loading, socket claim or durable owner startup.
    pub(super) fn check(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
    ) -> Result<(), String> {
        if self.generation == 0 {
            return Err(USAGE.into());
        }
        if self.stream_reset {
            self.settings.check_generated_stream_reset_operator()?;
            self.settings
                .check_generated_stream_reset_host(config, actor, reviewer, &[])?;
        } else if self.topology_control {
            if self.governed {
                self.settings.check_governed_generated_topology_operator()?;
                self.settings
                    .check_generated_topology_host(config, actor, reviewer, &[])?;
            } else {
                self.settings.check_generated_topology_operator()?;
                self.settings.check_independent_generated_topology_host(
                    config,
                    actor,
                    reviewer,
                    &[],
                )?;
            }
        } else if self.governed {
            self.settings.check_governed_generated_operator()?;
        } else {
            self.settings.check_generated_operator()?;
        }
        if !self.topology_control && !self.stream_reset {
            self.settings.check_host(config, actor, reviewer, &[])?;
        }
        let socket = resolve(&self.settings.socket)?;
        if socket.starts_with(resolve(&config.store)?) {
            return Err(
                "native operator socket must be outside the original authority store".into(),
            );
        }
        let review = reviewer.socket(actor.request);
        let stop = crate::workflow::control::socket_path(reviewer, actor.request);
        if let Some(control) = &self.settings.topology_control {
            let protected = [
                actor.socket.as_path(),
                review.as_path(),
                stop.as_path(),
                config.source.path(),
                self.settings.socket.as_path(),
            ];
            self.check_topology_paths(&protected)?;
            control.prepare(config, &protected)?;
        }
        for path in [
            actor.socket.as_path(),
            review.as_path(),
            stop.as_path(),
            config.source.path(),
        ] {
            if socket == resolve(path)? {
                return Err(
                    "native operator socket conflicts with original transport or source custody"
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// The existing exact recovery may already have fenced historical keys.
    /// This selection never turns a recorded receipt workflow into a live
    /// mutation service or silently drops requested authority.
    pub(super) fn check_recorded(&self) -> Result<(), String> {
        if self.settings.resolution.is_some()
            || self.settings.cancellation.is_some()
            || self.settings.abandonment.is_some()
            || self.settings.fence.is_some()
            || self.settings.narrowing.is_some()
            || self.settings.convening.is_some()
            || self.settings.policy_promotion.is_some()
            || self.settings.credibility_promotion.is_some()
            || self.settings.andon_window.is_some()
            || self.settings.topology_control.is_some()
            || self.settings.stream_reset.is_some()
        {
            return Err(
                "recorded native receipt recovery accepts only observation operator grants".into(),
            );
        }
        Ok(())
    }

    /// Like the check of the profile, for a series that outlives its first request.
    pub(super) fn check_lasts(&self, series: Duration) -> Result<(), String> {
        self.settings.check_lasts(series)
    }

    pub(super) fn start(
        &self,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        deadline: &Deadline,
    ) -> Result<shared::Service, String> {
        if self.stream_reset {
            shared::Service::start_generated_stream_reset(
                &self.settings,
                actor,
                port,
                driver,
                self.generation,
                deadline,
            )
        } else if self.topology_control && self.governed {
            shared::Service::start_generated_governed_topology(
                &self.settings,
                actor,
                port,
                driver,
                self.generation,
                deadline,
            )
        } else if self.topology_control {
            shared::Service::start_generated_topology(
                &self.settings,
                actor,
                port,
                driver,
                self.generation,
                deadline,
            )
        } else if self.governed {
            shared::Service::start_generated_governed(
                &self.settings,
                actor,
                port,
                driver,
                self.generation,
                deadline,
            )
        } else {
            shared::Service::start_generated(
                &self.settings,
                actor,
                port,
                driver,
                self.generation,
                deadline,
            )
        }
    }
}

/// Resolve existing ancestors without opening a source or authority store.
/// Missing output/socket suffixes retain their exact filesystem identity.
pub(super) fn resolve(path: &Path) -> Result<PathBuf, String> {
    let mut ancestor = std::path::absolute(path).map_err(super::debug)?;
    let mut suffix = Vec::new();
    loop {
        match std::fs::symlink_metadata(&ancestor) {
            Ok(_) => {
                let mut canonical = std::fs::canonicalize(&ancestor).map_err(super::debug)?;
                for component in suffix.into_iter().rev() {
                    canonical.push(component);
                }
                return Ok(canonical);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                suffix.push(
                    ancestor
                        .file_name()
                        .ok_or("missing native path ancestor")?
                        .to_os_string(),
                );
                if !ancestor.pop() {
                    return Err("missing native path ancestor".into());
                }
            }
            Err(error) => return Err(super::debug(error)),
        }
    }
}
